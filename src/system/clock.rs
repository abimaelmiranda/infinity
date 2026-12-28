//! Hora e data do PC, já no fuso da pessoa.
use super::os;
use crate::{language::translate, later, t};

pub(super) struct Now {
    pub hour: u16,
    pub minute: u16,
    pub day: u16,
    /// De 1 a 12.
    pub month: u16,
    /// Domingo é 0.
    pub weekday: u16,
}

/// Hora e data curta, como ("21:07", "dom, 27 dez").
pub fn read() -> (String, String) {
    os::clock::now().texts()
}

/// Quando algo aconteceu, em segundos Unix, como "dom, 27 dez às 21:07".
pub fn describe(at: u64) -> String {
    let (hour, date) = os::clock::at(at).texts();
    t!("{date} às {hour}", date, hour)
}

impl Now {
    fn texts(&self) -> (String, String) {
        const DAYS: [&str; 7] =
            [later!("dom"), later!("seg"), later!("ter"), later!("qua"), later!("qui"), later!("sex"), later!("sáb")];
        const MONTHS: [&str; 12] = [
            later!("jan"),
            later!("fev"),
            later!("mar"),
            later!("abr"),
            later!("mai"),
            later!("jun"),
            later!("jul"),
            later!("ago"),
            later!("set"),
            later!("out"),
            later!("nov"),
            later!("dez"),
        ];
        let weekday = translate(DAYS[usize::from(self.weekday) % 7]);
        let month = translate(MONTHS[usize::from(self.month).saturating_sub(1) % 12]);
        (format!("{:02}:{:02}", self.hour, self.minute), t!("{weekday}, {day} {month}", weekday, day = self.day, month))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hora_e_data_curtas() {
        let now = Now { hour: 9, minute: 5, day: 27, month: 12, weekday: 0 };
        assert_eq!(now.texts(), ("09:05".into(), "dom, 27 dez".into()));
    }
}
