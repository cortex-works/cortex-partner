use std::sync::{LazyLock, Mutex};

static CWD_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));
static ENV_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

pub(crate) fn cwd_lock() -> &'static Mutex<()> {
    &CWD_LOCK
}

pub(crate) fn env_lock() -> &'static Mutex<()> {
    &ENV_LOCK
}
