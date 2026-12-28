//! Hora local.
use crate::system::clock::Now;

pub fn now() -> Now {
    at(crate::model::now())
}

pub fn at(seconds: u64) -> Now {
    let mut time: libc::tm = unsafe { std::mem::zeroed() };
    let seconds = libc::time_t::try_from(seconds).unwrap_or_default();
    unsafe { libc::localtime_r(&seconds, &mut time) };
    let number = |value: i32| u16::try_from(value).unwrap_or_default();
    Now {
        hour: number(time.tm_hour),
        minute: number(time.tm_min),
        day: number(time.tm_mday),
        month: number(time.tm_mon + 1),
        weekday: number(time.tm_wday),
    }
}
