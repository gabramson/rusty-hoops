use std::ffi::{CStr, CString};
use std::fmt;
use std::os::raw::{c_char, c_double, c_int, c_void};
use std::path::Path;
use std::ptr;
use std::sync::OnceLock;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_NULL: c_int = 5;

const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;

const RTLD_LAZY: c_int = 1;

#[repr(C)]
struct Sqlite3 {
    _private: [u8; 0],
}

#[repr(C)]
struct Sqlite3Stmt {
    _private: [u8; 0],
}

type OpenV2Fn = unsafe extern "C" fn(*const c_char, *mut *mut Sqlite3, c_int, *const c_char) -> c_int;
type CloseFn = unsafe extern "C" fn(*mut Sqlite3) -> c_int;
type ExecFn = unsafe extern "C" fn(
    *mut Sqlite3,
    *const c_char,
    Option<extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
    *mut c_void,
    *mut *mut c_char,
) -> c_int;
type ErrMsgFn = unsafe extern "C" fn(*mut Sqlite3) -> *const c_char;
type FreeFn = unsafe extern "C" fn(*mut c_void);
type PrepareV2Fn =
    unsafe extern "C" fn(*mut Sqlite3, *const c_char, c_int, *mut *mut Sqlite3Stmt, *mut *const c_char) -> c_int;
type StepFn = unsafe extern "C" fn(*mut Sqlite3Stmt) -> c_int;
type FinalizeFn = unsafe extern "C" fn(*mut Sqlite3Stmt) -> c_int;
type BindInt64Fn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int, i64) -> c_int;
type BindDoubleFn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int, c_double) -> c_int;
type BindTextFn = unsafe extern "C" fn(
    *mut Sqlite3Stmt,
    c_int,
    *const c_char,
    c_int,
    isize,
) -> c_int;
type BindNullFn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> c_int;
type ColumnInt64Fn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> i64;
type ColumnDoubleFn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> c_double;
type ColumnTextFn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> *const u8;
type ColumnBytesFn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> c_int;
type ColumnTypeFn = unsafe extern "C" fn(*mut Sqlite3Stmt, c_int) -> c_int;

#[cfg_attr(target_os = "linux", link(name = "dl"))]
extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

struct SqliteApi {
    open_v2: OpenV2Fn,
    close: CloseFn,
    exec: ExecFn,
    errmsg: ErrMsgFn,
    free: FreeFn,
    prepare_v2: PrepareV2Fn,
    step: StepFn,
    finalize: FinalizeFn,
    bind_int64: BindInt64Fn,
    bind_double: BindDoubleFn,
    bind_text: BindTextFn,
    bind_null: BindNullFn,
    column_int64: ColumnInt64Fn,
    column_double: ColumnDoubleFn,
    column_text: ColumnTextFn,
    column_bytes: ColumnBytesFn,
    column_type: ColumnTypeFn,
}

unsafe fn load_sym<T: Copy>(handle: *mut c_void, name: &str) -> Result<T, Error> {
    let cname = CString::new(name).map_err(|_| Error::new("Invalid symbol name"))?;
    let ptr = dlsym(handle, cname.as_ptr());
    if ptr.is_null() {
        return Err(Error::new(format!("Missing SQLite symbol: {name}")));
    }
    Ok(std::mem::transmute_copy(&ptr))
}

fn api() -> Result<&'static SqliteApi, Error> {
    static API: OnceLock<Result<SqliteApi, String>> = OnceLock::new();
    let res = API.get_or_init(|| unsafe {
        let candidates = [
            "libsqlite3.so.0",
            "libsqlite3.so",
            "libsqlite3.dylib",
            "/usr/lib/x86_64-linux-gnu/libsqlite3.so.0",
            "/usr/lib/aarch64-linux-gnu/libsqlite3.so.0",
        ];
        let mut handle = ptr::null_mut();
        for name in candidates {
            if let Ok(cname) = CString::new(name) {
                let h = dlopen(cname.as_ptr(), RTLD_LAZY);
                if !h.is_null() {
                    handle = h;
                    break;
                }
            }
        }
        if handle.is_null() {
            return Err(
                "Could not dynamically load libsqlite3 (tried libsqlite3.so.0, libsqlite3.so, libsqlite3.dylib)"
                    .to_string(),
            );
        }
        let load = || -> Result<SqliteApi, Error> {
            Ok(SqliteApi {
                open_v2: load_sym(handle, "sqlite3_open_v2")?,
                close: load_sym(handle, "sqlite3_close")?,
                exec: load_sym(handle, "sqlite3_exec")?,
                errmsg: load_sym(handle, "sqlite3_errmsg")?,
                free: load_sym(handle, "sqlite3_free")?,
                prepare_v2: load_sym(handle, "sqlite3_prepare_v2")?,
                step: load_sym(handle, "sqlite3_step")?,
                finalize: load_sym(handle, "sqlite3_finalize")?,
                bind_int64: load_sym(handle, "sqlite3_bind_int64")?,
                bind_double: load_sym(handle, "sqlite3_bind_double")?,
                bind_text: load_sym(handle, "sqlite3_bind_text")?,
                bind_null: load_sym(handle, "sqlite3_bind_null")?,
                column_int64: load_sym(handle, "sqlite3_column_int64")?,
                column_double: load_sym(handle, "sqlite3_column_double")?,
                column_text: load_sym(handle, "sqlite3_column_text")?,
                column_bytes: load_sym(handle, "sqlite3_column_bytes")?,
                column_type: load_sym(handle, "sqlite3_column_type")?,
            })
        };
        load().map_err(|e| e.0)
    });
    res.as_ref().map_err(|e| Error::new(e.clone()))
}

#[derive(Debug, Clone)]
pub struct Error(pub String);

impl Error {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone)]
pub enum Param<'a> {
    Int(i64),
    Float(f64),
    Text(&'a str),
    Null,
}

pub struct Connection {
    api: &'static SqliteApi,
    handle: *mut Sqlite3,
}

impl Connection {
    pub fn open_readonly(path: &Path) -> Result<Self, Error> {
        Self::open_with_flags(path, SQLITE_OPEN_READONLY)
    }

    pub fn open_create(path: &Path) -> Result<Self, Error> {
        Self::open_with_flags(path, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE)
    }

    fn open_with_flags(path: &Path, flags: c_int) -> Result<Self, Error> {
        let api = api()?;
        let path_str = path
            .to_str()
            .ok_or_else(|| Error::new("Database path is not valid UTF-8"))?;
        let cpath = CString::new(path_str)
            .map_err(|_| Error::new("Database path contains null byte"))?;
        let mut handle: *mut Sqlite3 = ptr::null_mut();
        let rc = unsafe { (api.open_v2)(cpath.as_ptr(), &mut handle, flags, ptr::null()) };
        if rc != SQLITE_OK {
            let msg = if !handle.is_null() {
                let s = unsafe {
                    CStr::from_ptr((api.errmsg)(handle))
                        .to_string_lossy()
                        .into_owned()
                };
                unsafe { (api.close)(handle) };
                s
            } else {
                format!("SQLite open failed with code {rc}")
            };
            return Err(Error::new(format!("Failed to open '{}': {msg}", path_str)));
        }
        Ok(Self { api, handle })
    }

    fn last_error(&self) -> String {
        unsafe {
            CStr::from_ptr((self.api.errmsg)(self.handle))
                .to_string_lossy()
                .into_owned()
        }
    }

    pub fn exec_batch(&self, sql: &str) -> Result<(), Error> {
        let csql = CString::new(sql).map_err(|_| Error::new("SQL contains null byte"))?;
        let mut errmsg: *mut c_char = ptr::null_mut();
        let rc = unsafe { (self.api.exec)(self.handle, csql.as_ptr(), None, ptr::null_mut(), &mut errmsg) };
        if rc != SQLITE_OK {
            let msg = if !errmsg.is_null() {
                let s = unsafe { CStr::from_ptr(errmsg).to_string_lossy().into_owned() };
                unsafe { (self.api.free)(errmsg as *mut c_void) };
                s
            } else {
                self.last_error()
            };
            return Err(Error::new(format!("SQL error: {msg}")));
        }
        Ok(())
    }

    pub fn execute(&self, sql: &str, params: &[Param<'_>]) -> Result<(), Error> {
        let stmt = self.prepare(sql)?;
        stmt.bind_all(params)?;
        let rc = unsafe { (self.api.step)(stmt.stmt) };
        if rc != SQLITE_DONE && rc != SQLITE_ROW {
            return Err(Error::new(format!("SQL step error: {}", self.last_error())));
        }
        Ok(())
    }

    pub fn query_map<T, F>(&self, sql: &str, params: &[Param<'_>], mut f: F) -> Result<Vec<T>, Error>
    where
        F: FnMut(&Row<'_>) -> Result<T, Error>,
    {
        let stmt = self.prepare(sql)?;
        stmt.bind_all(params)?;
        let mut out = Vec::new();
        loop {
            let rc = unsafe { (self.api.step)(stmt.stmt) };
            if rc == SQLITE_ROW {
                let row = Row {
                    api: self.api,
                    stmt: stmt.stmt,
                };
                out.push(f(&row)?);
            } else if rc == SQLITE_DONE {
                break;
            } else {
                return Err(Error::new(format!("SQL query error: {}", self.last_error())));
            }
        }
        Ok(out)
    }

    pub fn query_one<T, F>(&self, sql: &str, params: &[Param<'_>], f: F) -> Result<Option<T>, Error>
    where
        F: FnOnce(&Row<'_>) -> Result<T, Error>,
    {
        let stmt = self.prepare(sql)?;
        stmt.bind_all(params)?;
        let rc = unsafe { (self.api.step)(stmt.stmt) };
        if rc == SQLITE_ROW {
            let row = Row {
                api: self.api,
                stmt: stmt.stmt,
            };
            Ok(Some(f(&row)?))
        } else if rc == SQLITE_DONE {
            Ok(None)
        } else {
            Err(Error::new(format!("SQL query error: {}", self.last_error())))
        }
    }

    fn prepare(&self, sql: &str) -> Result<Statement<'_>, Error> {
        let mut stmt: *mut Sqlite3Stmt = ptr::null_mut();
        let rc = unsafe {
            (self.api.prepare_v2)(
                self.handle,
                sql.as_ptr() as *const c_char,
                sql.len() as c_int,
                &mut stmt,
                ptr::null_mut(),
            )
        };
        if rc != SQLITE_OK {
            return Err(Error::new(format!(
                "SQL prepare error: {} (query: {})",
                self.last_error(),
                sql.trim()
            )));
        }
        Ok(Statement {
            conn: self,
            stmt,
        })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { (self.api.close)(self.handle) };
            self.handle = ptr::null_mut();
        }
    }
}

struct Statement<'a> {
    conn: &'a Connection,
    stmt: *mut Sqlite3Stmt,
}

impl Statement<'_> {
    fn bind_all(&self, params: &[Param<'_>]) -> Result<(), Error> {
        // SQLITE_TRANSIENT tells SQLite to copy the text buffer immediately.
        const SQLITE_TRANSIENT: isize = -1;
        for (idx, param) in params.iter().enumerate() {
            let pos = (idx + 1) as c_int;
            let rc = unsafe {
                match param {
                    Param::Int(v) => (self.conn.api.bind_int64)(self.stmt, pos, *v),
                    Param::Float(v) => (self.conn.api.bind_double)(self.stmt, pos, *v),
                    Param::Text(s) => (self.conn.api.bind_text)(
                        self.stmt,
                        pos,
                        s.as_ptr() as *const c_char,
                        s.len() as c_int,
                        SQLITE_TRANSIENT,
                    ),
                    Param::Null => (self.conn.api.bind_null)(self.stmt, pos),
                }
            };
            if rc != SQLITE_OK {
                return Err(Error::new(format!(
                    "SQL bind error at param {pos}: {}",
                    self.conn.last_error()
                )));
            }
        }
        Ok(())
    }
}

impl Drop for Statement<'_> {
    fn drop(&mut self) {
        if !self.stmt.is_null() {
            unsafe { (self.conn.api.finalize)(self.stmt) };
            self.stmt = ptr::null_mut();
        }
    }
}

pub struct Row<'a> {
    api: &'a SqliteApi,
    stmt: *mut Sqlite3Stmt,
}

impl Row<'_> {
    pub fn get_i64(&self, col: usize) -> i64 {
        unsafe { (self.api.column_int64)(self.stmt, col as c_int) }
    }

    pub fn get_opt_i64(&self, col: usize) -> Option<i64> {
        let ty = unsafe { (self.api.column_type)(self.stmt, col as c_int) };
        if ty == SQLITE_NULL {
            None
        } else {
            Some(self.get_i64(col))
        }
    }

    pub fn get_f64(&self, col: usize) -> f64 {
        unsafe { (self.api.column_double)(self.stmt, col as c_int) }
    }

    pub fn get_string(&self, col: usize) -> String {
        self.get_opt_string(col).unwrap_or_default()
    }

    pub fn get_opt_string(&self, col: usize) -> Option<String> {
        let ty = unsafe { (self.api.column_type)(self.stmt, col as c_int) };
        if ty == SQLITE_NULL {
            return None;
        }
        unsafe {
            let ptr = (self.api.column_text)(self.stmt, col as c_int);
            let len = (self.api.column_bytes)(self.stmt, col as c_int) as usize;
            if ptr.is_null() || len == 0 {
                return Some(String::new());
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            Some(String::from_utf8_lossy(slice).into_owned())
        }
    }
}
