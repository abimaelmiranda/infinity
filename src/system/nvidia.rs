//! NVML, a biblioteca de medição que vem com o driver da NVIDIA. É a mesma no Windows e no Linux.
use super::{
    os,
    sensors::{Gpu, Memory},
};
use std::{ffi::c_void, mem::transmute_copy, ptr};

type Device = *mut c_void;
type Number = unsafe extern "C" fn(Device, *mut u32) -> i32;

pub(super) struct Nvidia {
    device: Device,
    temperature: unsafe extern "C" fn(Device, u32, *mut u32) -> i32,
    usage: unsafe extern "C" fn(Device, *mut [u32; 2]) -> i32,
    /// Total, livre e usado.
    memory: unsafe extern "C" fn(Device, *mut [u64; 3]) -> i32,
    milliwatts: Number,
    fan: Number,
    shutdown: unsafe extern "C" fn() -> i32,
}

impl Nvidia {
    /// `None` sem placa ou driver da NVIDIA.
    pub fn open() -> Option<Self> {
        const FIRST: u32 = 0;
        unsafe {
            let library = os::library::Library::open(os::library::NVML)?;
            // Os tipos seguem o `nvml.h`; todos são ponteiros de função do mesmo tamanho.
            macro_rules! function {
                ($name:literal) => {
                    transmute_copy(&library.function($name)?)
                };
            }
            let init: unsafe extern "C" fn() -> i32 = function!(c"nvmlInit_v2");
            let first: unsafe extern "C" fn(u32, *mut Device) -> i32 = function!(c"nvmlDeviceGetHandleByIndex_v2");
            let mut nvidia = Self {
                device: ptr::null_mut(),
                temperature: function!(c"nvmlDeviceGetTemperature"),
                usage: function!(c"nvmlDeviceGetUtilizationRates"),
                memory: function!(c"nvmlDeviceGetMemoryInfo"),
                milliwatts: function!(c"nvmlDeviceGetPowerUsage"),
                fan: function!(c"nvmlDeviceGetFanSpeed"),
                shutdown: function!(c"nvmlShutdown"),
            };
            if init() != 0 {
                return None;
            }
            (first(FIRST, &mut nvidia.device) == 0).then_some(nvidia)
        }
    }

    pub fn read(&self) -> Gpu {
        const CHIP: u32 = 0;
        let number = |read: Number| {
            let mut value = 0;
            (unsafe { read(self.device, &mut value) } == 0).then_some(value)
        };
        let (mut temperature, mut usage, mut memory) = (0, [0; 2], [0; 3]);
        unsafe {
            Gpu {
                temperature: ((self.temperature)(self.device, CHIP, &mut temperature) == 0).then_some(temperature),
                usage: ((self.usage)(self.device, &mut usage) == 0).then_some(usage[0]),
                memory: ((self.memory)(self.device, &mut memory) == 0)
                    .then_some(Memory { used: memory[2], total: memory[0] }),
                watts: number(self.milliwatts).map(|power| power.div_ceil(1000)),
                fan: number(self.fan),
            }
        }
    }
}

impl Drop for Nvidia {
    fn drop(&mut self) {
        unsafe { (self.shutdown)() };
    }
}
