//! O idioma do sistema.
use super::os;

/// Como `pt-BR`; vazio quando o sistema não diz.
pub fn code() -> String {
    os::language::code()
}
