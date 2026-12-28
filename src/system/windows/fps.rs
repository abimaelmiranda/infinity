//! Avisos de quadro que o próprio Windows emite (ETW). Ele só os entrega a quem tem permissão; veja `permission`.
use super::wide;
use crate::{
    system::fps::{Meter, Route, Shared, lock},
    t,
};
use anyhow::{Result, bail};
use std::{
    mem, ptr,
    sync::{Arc, Mutex},
    thread::JoinHandle,
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS},
        System::Diagnostics::Etw::{
            CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, ENABLE_TRACE_PARAMETERS, ENABLE_TRACE_PARAMETERS_VERSION_2,
            EVENT_CONTROL_CODE_ENABLE_PROVIDER, EVENT_FILTER_DESCRIPTOR, EVENT_FILTER_EVENT_ID,
            EVENT_FILTER_TYPE_EVENT_ID, EVENT_HEADER_FLAG_32_BIT_HEADER, EVENT_RECORD, EVENT_TRACE_CONTROL_STOP,
            EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2, OpenTraceW,
            PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE, ProcessTrace,
            StartTraceW, TRACE_LEVEL_INFORMATION, WNODE_FLAG_TRACED_GUID,
        },
    },
    core::GUID,
};

struct Provider {
    id: GUID,
    event: u16,
    keyword: u64,
}

const DXGI: Provider =
    Provider { id: GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9), event: 42, keyword: 0x2 };
const D3D9: Provider = Provider { id: GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9), event: 1, keyword: 0x2 };
const KERNEL: Provider =
    Provider { id: GUID::from_u128(0x802ec45a_1e99_4b83_9920_87c98277ba9d), event: 184, keyword: 0x800_0001 };

fn same(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

/// Escuta aberta; para quando o valor some.
pub struct Listener {
    /// A thread de leitura escreve aqui por um ponteiro.
    _meter: Shared,
    control: CONTROLTRACE_HANDLE,
    reader: PROCESSTRACE_HANDLE,
    thread: Option<JoinHandle<()>>,
}

const NAME: &str = "Infinity-FPS";

/// O Windows escreve o nome da escuta logo depois da estrutura.
#[repr(C)]
struct Properties {
    main: EVENT_TRACE_PROPERTIES,
    name: [u16; 64],
}

impl Properties {
    fn new() -> Self {
        const BY_CLOCK: u32 = 1;
        let mut properties: Self = unsafe { mem::zeroed() };
        properties.main.Wnode.BufferSize = mem::size_of::<Self>() as u32;
        properties.main.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        properties.main.Wnode.ClientContext = BY_CLOCK;
        properties.main.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        properties.main.FlushTimer = 1;
        properties.main.LoggerNameOffset = mem::offset_of!(Self, name) as u32;
        properties
    }
}

fn stop(control: CONTROLTRACE_HANDLE) {
    let name = wide(NAME);
    let mut properties = Properties::new();
    unsafe { ControlTraceW(control, name.as_ptr(), (&raw mut properties).cast(), EVENT_TRACE_CONTROL_STOP) };
}

impl Listener {
    pub fn start(meter: Shared) -> Result<Self> {
        let mut name = wide(NAME);
        // Uma escuta sobrevive ao programa que a abriu; se ele caiu, a antiga ainda está lá.
        stop(unsafe { mem::zeroed() });
        let mut control: CONTROLTRACE_HANDLE = unsafe { mem::zeroed() };
        let mut properties = Properties::new();
        match unsafe { StartTraceW(&mut control, name.as_ptr(), (&raw mut properties).cast()) } {
            ERROR_SUCCESS => {}
            ERROR_ACCESS_DENIED => bail!(t!("falta a permissão do Windows para medir FPS")),
            code => bail!(t!(
                "o Windows não abriu a medição de FPS: {problem}",
                problem = std::io::Error::from_raw_os_error(code as i32)
            )),
        }
        for provider in [&DXGI, &D3D9, &KERNEL] {
            enable(control, provider);
        }
        let mut log: EVENT_TRACE_LOGFILEW = unsafe { mem::zeroed() };
        log.LoggerName = name.as_mut_ptr();
        log.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(received);
        // Vale enquanto a thread de leitura existir, e o `Drop` espera por ela.
        log.Context = Arc::as_ptr(&meter).cast_mut().cast();
        let reader = unsafe { OpenTraceW(&mut log) };
        if reader.Value == u64::MAX {
            let error = std::io::Error::last_os_error();
            stop(control);
            bail!(t!("o Windows não abriu a leitura de FPS: {error}", error));
        }
        let thread = std::thread::spawn(move || {
            unsafe { ProcessTrace(&reader, 1, ptr::null(), ptr::null()) };
        });
        Ok(Self { _meter: meter, control, reader, thread: Some(thread) })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        stop(self.control);
        unsafe { CloseTrace(self.reader) };
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}

/// Pede só o aviso que interessa; os outros nem chegam aqui.
fn enable(control: CONTROLTRACE_HANDLE, provider: &Provider) {
    let mut only: EVENT_FILTER_EVENT_ID = unsafe { mem::zeroed() };
    (only.FilterIn, only.Count, only.Events) = (true, 1, [provider.event]);
    let mut filter = EVENT_FILTER_DESCRIPTOR {
        Ptr: &raw const only as u64,
        Size: mem::size_of_val(&only) as u32,
        Type: EVENT_FILTER_TYPE_EVENT_ID,
    };
    let mut parameters: ENABLE_TRACE_PARAMETERS = unsafe { mem::zeroed() };
    parameters.Version = ENABLE_TRACE_PARAMETERS_VERSION_2;
    parameters.EnableFilterDesc = &mut filter;
    parameters.FilterDescCount = 1;
    let level = TRACE_LEVEL_INFORMATION as u8;
    // Se um deles falhar, os outros ainda cobrem a maior parte dos jogos.
    unsafe {
        let code = EVENT_CONTROL_CODE_ENABLE_PROVIDER;
        EnableTraceEx2(control, &provider.id, code, level, provider.keyword, 0, 0, &parameters)
    };
}

unsafe extern "system" fn received(record: *mut EVENT_RECORD) {
    let record = unsafe { &*record };
    let header = &record.EventHeader;
    let is =
        |provider: &Provider| header.EventDescriptor.Id == provider.event && same(&header.ProviderId, &provider.id);
    let route = if is(&KERNEL) {
        Route::Kernel
    } else if is(&DXGI) || is(&D3D9) {
        let data = unsafe { bytes(record) };
        match directx(data, u32::from(header.Flags) & EVENT_HEADER_FLAG_32_BIT_HEADER != 0) {
            Some(chain) => Route::Game(chain),
            None => return,
        }
    } else {
        return;
    };
    let meter = unsafe { &*record.UserContext.cast::<Mutex<Meter>>() };
    lock(meter).frame(header.ProcessId, route, header.TimeStamp);
}

unsafe fn bytes(record: &EVENT_RECORD) -> &[u8] {
    if record.UserData.is_null() {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(record.UserData.cast(), usize::from(record.UserDataLength)) }
}

/// O aviso começa com o endereço da janela de desenho e as opções. `None` para um quadro só de teste.
fn directx(data: &[u8], is_32_bit: bool) -> Option<u64> {
    const TEST: u32 = 1;
    let (address, rest) = data.split_at_checked(if is_32_bit { 4 } else { 8 })?;
    let flags = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?);
    let address = address.iter().rev().fold(0, |value, byte| (value << 8) | u64::from(*byte));
    (flags & TEST == 0).then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_o_aviso_do_directx() {
        let wide = [1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0];
        assert_eq!(directx(&wide, false), Some(0x2_0000_0001));
        assert_eq!(directx(&[5, 0, 0, 0, 1, 0, 0, 0], true), None, "quadro de teste");
        assert_eq!(directx(&[5, 0, 0], true), None);
    }
}
