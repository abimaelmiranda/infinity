//! O que fica guardado quando o app fecha por erro, para a pessoa mandar a quem o faz, se quiser. Nada é enviado.
//!
//! Cada falha deixa em `falhas`, na pasta de dados, um texto com o que aconteceu e o retrato do app (`.dmp`). Ficam as
//! três mais recentes. `watch` observa as falhas; `Reports` cuida dos arquivos.
mod reports;
mod watch;

pub use reports::Reports;
pub use watch::watch;
