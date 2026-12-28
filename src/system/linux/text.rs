//! O Linux conta quase tudo em texto. Aqui ficam só as leituras, sem tocar no sistema: por isso os testes deste
//! arquivo rodam em qualquer PC, com `rustc --test src/system/linux/text.rs`.

/// Separa os argumentos como um terminal: aspas juntam, e `\"` é uma aspa. `None` se uma aspa ficou aberta.
pub fn split_args(text: &str) -> Option<Vec<String>> {
    let mut list = Vec::new();
    let mut current: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            // Nos caminhos do Windows a barra invertida é só uma barra.
            '\\' if quote != Some('\'') && matches!(letters.peek(), Some('"' | '\\')) => {
                current.get_or_insert_default().extend(letters.next());
            }
            '"' | '\'' if quote.is_none() => {
                quote = Some(letter);
                current.get_or_insert_default();
            }
            _ if quote == Some(letter) => quote = None,
            _ if quote.is_none() && letter.is_whitespace() => list.extend(current.take()),
            _ => current.get_or_insert_default().push(letter),
        }
    }
    list.extend(current);
    quote.is_none().then_some(list)
}

/// Discos montados, de `/proc/self/mountinfo`, sem os do próprio sistema.
pub fn mounts(info: &str) -> Vec<String> {
    const SYSTEM: [&str; 13] =
        ["/boot", "/efi", "/etc", "/home", "/nix", "/opt", "/proc", "/root", "/snap", "/srv", "/tmp", "/usr", "/var"];
    let inside = |path: &str, folder: &str| {
        path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let mut list: Vec<String> = Vec::new();
    for line in info.lines() {
        let Some((mount, source)) = line.split_once(" - ") else { continue };
        let device = source.split(' ').nth(1).is_some_and(|source| source.starts_with("/dev/"));
        let Some(path) = mount.split(' ').nth(4).map(unescape) else { continue };
        if device && path != "/" && !SYSTEM.iter().any(|folder| inside(&path, folder)) && !list.contains(&path) {
            list.push(path);
        }
    }
    list
}

/// Um espaço no caminho vem como `\040`.
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'\\').then(|| text.get(at + 1..at + 4)).flatten();
        match code.and_then(|code| u8::from_str_radix(code, 8).ok()) {
            Some(byte) => {
                plain.push(byte);
                at += 4;
            }
            None => {
                plain.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&plain).into_owned()
}

/// Memória total e disponível em bytes, de `/proc/meminfo`.
pub fn memory(info: &str) -> Option<(u64, u64)> {
    let value = |name: &str| {
        let line = info.lines().find_map(|line| line.strip_prefix(name))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    };
    Some((value("MemTotal:")?, value("MemAvailable:")?))
}

/// Tempo ocioso e total do processador, da primeira linha de `/proc/stat`.
pub fn cpu_times(stat: &str) -> Option<(u64, u64)> {
    // Os dois últimos números são de máquinas virtuais e já estão no primeiro.
    let numbers = stat.lines().next()?.strip_prefix("cpu ")?.split_whitespace().take(8);
    let times: Vec<u64> = numbers.map(|number| number.parse().ok()).collect::<Option<_>>()?;
    Some((times.get(3)? + times.get(4)?, times.iter().sum()))
}

/// O processo que abriu este, de `/proc/<pid>/stat`. O nome pode ter espaços e parênteses.
pub fn parent(stat: &str) -> Option<u32> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

/// Valor de uma variável em `/proc/<pid>/environ`.
pub fn variable<'a>(environment: &'a str, name: &str) -> Option<&'a str> {
    environment.split('\0').find_map(|entry| entry.strip_prefix(name)?.strip_prefix('='))
}

/// O programa de Windows em uma linha de comando do Wine, de `/proc/<pid>/cmdline`.
pub fn windows_program(command: &str) -> Option<&str> {
    command.split('\0').find(|part| part.to_ascii_lowercase().ends_with(".exe"))
}

/// Separa `D:\Jogos\a.exe` na letra, minúscula, e no resto com as barras do Linux.
pub fn drive(path: &str) -> Option<(char, String)> {
    let (letter, rest) = path.split_once(':')?;
    let mut letters = letter.chars();
    let letter = letters.next().filter(|letter| letter.is_ascii_alphabetic() && letters.next().is_none())?;
    Some((letter.to_ascii_lowercase(), rest.replace('\\', "/").trim_start_matches('/').into()))
}

/// Volume de 0 a 100 na resposta do `wpctl`: `Volume: 0.45 [MUTED]`.
pub fn volume(answer: &str) -> Option<u8> {
    let level: f32 = answer.split_whitespace().nth(1)?.parse().ok()?;
    Some((level * 100.).round().clamp(0., 100.) as u8)
}

/// Ordem de escolha de um Proton pelo nome da pasta: o GE primeiro, e o mais novo de cada tipo.
pub fn proton_rank(name: &str) -> (u8, Vec<u32>) {
    let kind = match name {
        _ if name.starts_with("GE-Proton") => 2,
        _ if name.contains("Experimental") => 1,
        _ => 0,
    };
    let numbers = name.split(|c: char| !c.is_ascii_digit()).filter_map(|number| number.parse().ok());
    (kind, numbers.collect())
}

/// Um caminho para a linha `Exec` de um arquivo `.desktop`.
pub fn desktop_quoted(path: &str) -> String {
    let mut quoted = String::from("\"");
    for letter in path.chars() {
        match letter {
            // A barra passa por duas leituras: a do arquivo e a da linha de comando.
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(letter);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(letter),
        }
    }
    quoted + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separa_argumentos_como_um_terminal() {
        let args = |text| split_args(text).unwrap();
        assert_eq!(args(r#"-a "um dois" 'tres "4"' x"" "" "#), ["-a", "um dois", "tres \"4\"", "x", ""]);
        assert_eq!(args(r#"C:\Jogos\a.exe "Z:\\b" \"c"#), [r"C:\Jogos\a.exe", r"Z:\b", "\"c"]);
        assert!(args("  ").is_empty() && split_args("\"aberta").is_none());
    }

    #[test]
    fn acha_os_discos_de_jogos() {
        let info = "\
22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
23 22 0:21 / /proc rw - proc proc rw
24 22 259:1 / /boot/efi rw shared:2 - vfat /dev/nvme0n1p1 rw
25 22 259:3 / /home rw shared:3 - ext4 /dev/nvme0n1p3 rw
26 22 8:1 / /mnt/Meus\\040Jogos rw shared:4 - ntfs3 /dev/sda1 rw
27 22 8:17 / /run/media/ana/A\\303\\247\\303\\243o rw - ext4 /dev/sdb1 rw
28 22 8:33 / /games rw - btrfs /dev/sdc1 rw
29 22 0:50 / /mnt/rede rw - cifs //servidor/x rw";
        assert_eq!(mounts(info), ["/mnt/Meus Jogos", "/run/media/ana/Ação", "/games"]);
    }

    #[test]
    fn le_memoria_processador_e_volume() {
        let info = "MemTotal:       16000 kB\nMemFree:  10 kB\nMemAvailable:    4000 kB\n";
        assert_eq!(memory(info), Some((16_384_000, 4_096_000)));
        assert_eq!(cpu_times("cpu  10 1 5 80 4 0 0 0 9 9\ncpu0 1 1 1 1"), Some((84, 100)));
        assert_eq!((volume("Volume: 0.45 [MUTED]\n"), volume("Volume: 1.30"), volume("")), (Some(45), Some(100), None));
    }

    #[test]
    fn entende_um_jogo_de_windows() {
        assert_eq!(parent("42 (Jogo (demo) 2) S 7 42 42 0"), Some(7));
        let command = "Z:\\home\\ana\\Jogo\\Jogo.EXE\0-tela\0";
        let program = windows_program(command).unwrap();
        assert_eq!(drive(program), Some(('z', "home/ana/Jogo/Jogo.EXE".into())));
        assert_eq!((drive("/usr/bin/x:y"), windows_program("/usr/bin/bash\0-c\0")), (None, None));
        assert_eq!(variable("A=1\0WINEPREFIX=/p/pfx\0", "WINEPREFIX"), Some("/p/pfx"));
        assert_eq!(variable("WINEPREFIX2=x\0", "WINEPREFIX"), None);
    }

    #[test]
    fn escolhe_o_proton_mais_novo() {
        let names = ["Proton 9.0 (Beta)", "GE-Proton9-27", "Proton - Experimental", "GE-Proton10-4", "GE-Proton10-25"];
        assert_eq!(names.into_iter().max_by_key(|name| proton_rank(name)), Some("GE-Proton10-25"));
        assert_eq!(names[..3].iter().max_by_key(|name| proton_rank(name)), Some(&"GE-Proton9-27"));
    }

    #[test]
    fn caminho_estranho_nao_vira_comando() {
        assert_eq!(desktop_quoted("/opt/a b/$x%f"), r#""/opt/a b/\\$x%%f""#);
    }
}
