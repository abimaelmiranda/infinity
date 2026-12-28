//! Progresso ao vivo dos downloads da Steam.
//!
//! O manifesto do jogo só é regravado de minutos em minutos. Durante o download, porém, a Steam
//! acrescenta um registro em `downloading/state_*.patch` para cada pedaço de 1 MB que termina, e
//! reserva os arquivos já no tamanho final. Contar uns contra os outros dá o progresso do momento.
use super::local::{self, Manifest};
use crate::download::{Download, Phase};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::Path,
    time::{Duration, Instant},
};

const PIECE: u64 = 1 << 20;
/// Cabeçalho e registro têm o mesmo tamanho nos arquivos de estado.
const RECORD: u64 = 24;
/// Janela da velocidade média.
const WINDOW: Duration = Duration::from_secs(12);
/// A partir daqui sem nenhum pedaço novo, o download está parado.
const STALLED: Duration = Duration::from_secs(20);
/// Parte dos arquivos que precisa estar reservada para o total ser confiável.
const RESERVED: f64 = 0.95;

const PAUSED: u64 = 512;

#[derive(Default)]
struct Track {
    /// Bytes a gravar e quantos pedaços eles dão.
    pieces: Option<(u64, u64)>,
    samples: VecDeque<(Instant, u64)>,
    /// Última vez que um pedaço terminou.
    moved: Option<Instant>,
}

/// Guarda o histórico recente de cada download, para medir a velocidade.
#[derive(Default)]
pub struct Tracker {
    tracks: HashMap<u32, Track>,
}

impl Tracker {
    /// Atualizações de jogos já instalados ficam de fora, porque eles continuam na biblioteca.
    pub fn poll(&mut self, root: &Path, now: Instant) -> HashMap<u32, Download> {
        let pending: Vec<Manifest> = local::manifests(root).into_iter().filter(|game| !game.is_installed()).collect();
        self.tracks.retain(|appid, _| pending.iter().any(|game| game.appid == *appid));
        pending
            .iter()
            .map(|manifest| (manifest.appid, self.tracks.entry(manifest.appid).or_default().measure(manifest, now)))
            .collect()
    }
}

impl Track {
    fn measure(&mut self, manifest: &Manifest, now: Instant) -> Download {
        let state = &manifest.state;
        let total = state.number("BytesToDownload");
        if total == 0 {
            return Download::default();
        }
        let saved = state.number("BytesDownloaded") as f64 / total as f64;
        let live = self.live(manifest, now);
        let fraction = live.unwrap_or(0.).max(saved).min(1.);
        let stalled = live.is_some() && self.moved.is_some_and(|moved| now.duration_since(moved) >= STALLED);
        let phase = match () {
            _ if fraction >= 0.999 => Phase::Finishing,
            _ if stalled || state.number("StateFlags") & PAUSED != 0 => Phase::Stopped,
            _ => Phase::Downloading,
        };
        let speed = if phase == Phase::Downloading { self.speed(total) } else { 0 };
        Download { phase, fraction: fraction as f32, total, speed }
    }

    /// Fração pelos pedaços prontos; `None` se a Steam ainda está reservando os arquivos.
    fn live(&mut self, manifest: &Manifest, now: Instant) -> Option<f64> {
        let folder = manifest.apps.join("downloading");
        let to_write = manifest.state.number("BytesToStage");
        if self.pieces.is_none_or(|(size, _)| size != to_write) {
            let (size, pieces) = reserved(&folder.join(manifest.appid.to_string()));
            self.pieces = (pieces > 0 && size as f64 >= to_write as f64 * RESERVED).then_some((to_write, pieces));
        }
        let (_, pieces) = self.pieces?;
        let done = finished(&folder, manifest.appid)?;
        if self.samples.back().is_none_or(|(_, last)| *last != done) {
            self.moved = Some(now);
        }
        self.samples.push_back((now, done));
        while self.samples.len() > 2 && now.duration_since(self.samples[0].0) > WINDOW {
            self.samples.pop_front();
        }
        Some(done as f64 / pieces as f64)
    }

    fn speed(&self, total: u64) -> u64 {
        let (Some((start, from)), Some((end, to)), Some((_, pieces))) =
            (self.samples.front(), self.samples.back(), self.pieces)
        else {
            return 0;
        };
        let seconds = end.duration_since(*start).as_secs_f64();
        // Com poucos segundos de medida o número pula demais.
        if seconds < 3. {
            return 0;
        }
        (to.saturating_sub(*from) as f64 / pieces as f64 * total as f64 / seconds) as u64
    }
}

/// Tamanho dos arquivos reservados e quantos pedaços eles têm.
fn reserved(folder: &Path) -> (u64, u64) {
    let (mut size, mut pieces) = (0, 0);
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(info) = entry.metadata() else { continue };
        if info.is_dir() {
            let inner = reserved(&entry.path());
            size += inner.0;
            pieces += inner.1;
        } else {
            size += info.len();
            pieces += info.len().div_ceil(PIECE);
        }
    }
    (size, pieces)
}

/// Pedaços prontos em todos os depots do jogo.
fn finished(folder: &Path, appid: u32) -> Option<u64> {
    let prefix = format!("state_{appid}_");
    let sizes = fs::read_dir(folder).ok()?.flatten().filter_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Pelo caminho: a listagem da pasta mostra o tamanho antigo de um arquivo ainda aberto.
        (name.starts_with(&prefix) && name.ends_with(".patch")).then(|| fs::metadata(entry.path()).ok())?
    });
    sizes.map(|info| (info.len() / RECORD).saturating_sub(1)).reduce(|a, b| a + b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 MB a gravar em dois arquivos, que viram 100 bytes de download para facilitar a conta.
    fn library(flags: u32) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("steamapps/downloading/3/dados");
        fs::create_dir_all(&folder).unwrap();
        for (name, pieces) in [("a.pak", 6), ("b.pak", 4)] {
            fs::File::create(folder.join(name)).unwrap().set_len(pieces * PIECE).unwrap();
        }
        let manifest = format!(
            r#""AppState" {{ "appid" "3" "StateFlags" "{flags}" "BytesToDownload" "100" "BytesDownloaded" "10" "BytesToStage" "{}" }}"#,
            10 * PIECE
        );
        fs::write(dir.path().join("steamapps/appmanifest_3.acf"), manifest).unwrap();
        dir
    }

    fn finish(dir: &tempfile::TempDir, depot: u32, pieces: u64) {
        let path = dir.path().join(format!("steamapps/downloading/state_3_{depot}.patch"));
        fs::write(path, vec![0; ((pieces + 1) * RECORD) as usize]).unwrap();
    }

    #[test]
    fn mede_pelos_pedacos_prontos() {
        let (dir, mut tracker, start) = (library(1026), Tracker::default(), Instant::now());
        let mut poll = |after: u64| tracker.poll(dir.path(), start + Duration::from_secs(after))[&3];
        let first = poll(0);
        assert_eq!((first.phase, first.fraction), (Phase::Downloading, 0.1), "sem registros, vale o manifesto");

        finish(&dir, 7, 2);
        finish(&dir, 8, 1);
        assert_eq!(poll(1).fraction, 0.3);
        finish(&dir, 8, 3);
        let later = poll(11);
        assert_eq!((later.fraction, later.speed, later.done()), (0.5, 2, 50));
        assert_eq!(later.remaining(), Some(Duration::from_secs(25)));

        assert_eq!(poll(31).phase, Phase::Stopped, "20 segundos sem nada novo");
        finish(&dir, 8, 8);
        assert_eq!(poll(32).phase, Phase::Finishing);
    }

    #[test]
    fn respeita_pausa_e_esquece_o_que_terminou() {
        let (dir, mut tracker) = (library(1026 | 512), Tracker::default());
        assert_eq!(tracker.poll(dir.path(), Instant::now())[&3].phase, Phase::Stopped);
        fs::remove_file(dir.path().join("steamapps/appmanifest_3.acf")).unwrap();
        assert!(tracker.poll(dir.path(), Instant::now()).is_empty());
        assert!(tracker.tracks.is_empty());
    }
}
