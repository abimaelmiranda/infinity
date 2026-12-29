//! Permissão para medir FPS: participar do grupo do Windows "Usuários de log de desempenho".
use super::{run_as_admin, system_tool, wide};
use crate::t;
use anyhow::{Context, Result, bail};
use std::ptr;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, LocalFree},
    Security::{
        Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW},
        CheckTokenMembership, GetTokenInformation, PSID, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

/// Os nomes mudam com o idioma do Windows; estes números, não.
const PERFORMANCE_LOG_USERS: &str = "S-1-5-32-559";
const ADMINISTRATORS: &str = "S-1-5-32-544";

/// Vale para esta sessão do Windows. Quem acabou de entrar no grupo precisa sair e entrar de novo.
pub fn has_performance_access() -> bool {
    belongs(PERFORMANCE_LOG_USERS) || belongs(ADMINISTRATORS)
}

fn belongs(group: &str) -> bool {
    let mut sid: PSID = ptr::null_mut();
    let mut member = 0;
    unsafe {
        if ConvertStringSidToSidW(wide(group).as_ptr(), &mut sid) == 0 {
            return false;
        }
        let ok = CheckTokenMembership(ptr::null_mut(), sid, &mut member);
        LocalFree(sid);
        ok != 0 && member != 0
    }
}

/// Coloca o usuário atual no grupo. O Windows mostra o pedido de administrador; a chamada espera a resposta.
pub fn request_performance_access() -> Result<()> {
    // A conta vai pelo número: quem aprovar o pedido pode ser outro administrador.
    let user = current_user()?;
    let script = format!(
        "try {{ Add-LocalGroupMember -SID '{PERFORMANCE_LOG_USERS}' -Member '{user}' -ErrorAction Stop }} \
         catch [Microsoft.PowerShell.Commands.MemberExistsException] {{ }} catch {{ exit 1 }}"
    );
    let shell = system_tool(r"WindowsPowerShell\v1.0\powershell.exe")?;
    let shell = shell.to_str().context(t!("a pasta do Windows tem um nome inesperado"))?;
    match run_as_admin(shell, &format!("-NoProfile -NonInteractive -Command \"{script}\""))? {
        0 => Ok(()),
        _ => bail!(t!("o Windows não incluiu sua conta no grupo")),
    }
}

/// O número da conta, que não muda com o nome.
pub fn current_user() -> Result<String> {
    unsafe {
        let mut token: HANDLE = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            bail!(t!("não foi possível identificar a sua conta: {problem}", problem = std::io::Error::last_os_error()));
        }
        // Alinhado para a estrutura que o Windows escreve no começo.
        let mut buffer = [0u64; 32];
        let mut size = 0;
        let ok =
            GetTokenInformation(token, TokenUser, buffer.as_mut_ptr().cast(), size_of_val(&buffer) as u32, &mut size);
        CloseHandle(token);
        let mut text = ptr::null_mut();
        if ok == 0 || ConvertSidToStringSidW((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text) == 0 {
            bail!(t!("não foi possível identificar a sua conta: {problem}", problem = std::io::Error::last_os_error()));
        }
        let length = (0..).take_while(|index| *text.add(*index) != 0).count();
        let user = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(user)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifica_conta_e_grupos() {
        const EVERYONE: &str = "S-1-1-0";
        assert!(current_user().unwrap().starts_with("S-1-"));
        assert!(belongs(EVERYONE));
        assert!(!belongs("S-1-5-32-999") && !belongs("lixo"));
    }
}
