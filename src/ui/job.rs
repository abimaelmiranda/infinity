//! Trabalho de fundo que roda um de cada vez.

/// Um pedido feito no meio do trabalho não se perde: vira mais uma rodada quando ele termina.
#[derive(Default, PartialEq)]
pub enum Job {
    #[default]
    Idle,
    Running,
    Again,
}

impl Job {
    /// `true` quando quem chamou deve começar agora.
    pub fn start(&mut self) -> bool {
        let idle = *self == Job::Idle;
        *self = if idle { Job::Running } else { Job::Again };
        idle
    }

    /// `true` quando pediram mais uma rodada.
    pub fn finish(&mut self) -> bool {
        std::mem::take(self) == Job::Again
    }

    pub fn is_running(&self) -> bool {
        *self != Job::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::Job;

    #[test]
    fn pedido_no_meio_vira_outra_rodada() {
        let mut job = Job::default();
        assert!(job.start() && !job.start() && !job.start());
        assert!(job.finish(), "os dois pedidos viram uma rodada só");
        assert!(!job.is_running() && job.start());
        assert!(!job.finish());
    }
}
