//! Hora local.
use crate::system::clock::Now;
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::{
        SystemInformation::GetLocalTime,
        Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    },
};

pub fn now() -> Now {
    let mut time: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut time) };
    read(time)
}

pub fn at(seconds: u64) -> Now {
    // O Windows conta em décimos de microssegundo desde 1601.
    let ticks = (seconds + 11_644_473_600) * 10_000_000;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut world: SYSTEMTIME = unsafe { std::mem::zeroed() };
    let mut local = world;
    unsafe {
        FileTimeToSystemTime(&file, &mut world);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &world, &mut local);
    }
    read(local)
}

fn read(time: SYSTEMTIME) -> Now {
    Now { hour: time.wHour, minute: time.wMinute, day: time.wDay, month: time.wMonth, weekday: time.wDayOfWeek }
}
