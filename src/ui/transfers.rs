//! O que está entrando e saindo do disco.
use infinity::download::Download;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// Instalação ou atualização pedida aqui.
#[derive(Default)]
struct Order {
    cancel: Arc<AtomicBool>,
    /// `None` enquanto não virou download.
    progress: Option<Download>,
}

#[derive(Default)]
pub struct Transfers {
    ours: HashMap<String, Order>,
    /// O que os clientes das lojas baixam por conta própria.
    theirs: HashMap<String, Download>,
    removing: HashSet<String>,
}

impl Transfers {
    /// Alguma instalação ou atualização pedida aqui está em andamento.
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<_> = self.ours.keys().chain(self.theirs.keys()).cloned().collect();
        ids.sort();
        ids.dedup();
        ids
    }

    pub fn any_ours(&self) -> bool {
        !self.ours.is_empty()
    }

    /// Registra um pedido e devolve o sinal que manda parar.
    pub fn begin(&mut self, id: &str) -> Arc<AtomicBool> {
        let order = Order::default();
        let cancel = order.cancel.clone();
        self.ours.insert(id.into(), order);
        cancel
    }

    pub fn progress(&mut self, id: &str, download: Download) {
        if let Some(order) = self.ours.get_mut(id) {
            order.progress = Some(download);
        }
    }

    /// Nosso pedido acabou. Se o cliente da loja o assumiu, o andamento segue vindo dela.
    pub fn finish(&mut self, id: &str) {
        self.ours.remove(id);
    }

    /// Manda parar um pedido feito aqui; `false` quando ele não é nosso.
    pub fn stop(&self, id: &str) -> bool {
        self.ours.get(id).inspect(|order| order.cancel.store(true, Ordering::Relaxed)).is_some()
    }

    pub fn set_from_stores(&mut self, downloads: HashMap<String, Download>) {
        self.theirs = downloads;
    }

    pub fn is_ours(&self, id: &str) -> bool {
        self.ours.contains_key(id)
    }

    pub fn installing(&self, id: &str) -> bool {
        self.is_ours(id) || self.theirs.contains_key(id)
    }

    /// `None` também para um pedido que ainda não virou download.
    pub fn download(&self, id: &str) -> Option<&Download> {
        self.ours.get(id).and_then(|order| order.progress.as_ref()).or_else(|| self.theirs.get(id))
    }

    pub fn begin_removal(&mut self, id: &str) {
        self.removing.insert(id.into());
    }

    pub fn end_removal(&mut self, id: &str) {
        self.removing.remove(id);
    }

    pub fn removing(&self, id: &str) -> bool {
        self.removing.contains(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download(fraction: f32) -> Download {
        Download { fraction, ..Download::default() }
    }

    #[test]
    fn o_que_vem_das_lojas_nao_apaga_o_nosso() {
        let mut transfers = Transfers::default();
        transfers.begin("epic:a");
        transfers.progress("epic:a", download(0.5));
        transfers.set_from_stores(HashMap::from([("steam:1".to_string(), download(0.1))]));
        assert!(transfers.installing("epic:a") && transfers.installing("steam:1"));
        transfers.set_from_stores(HashMap::new());
        assert!(transfers.installing("epic:a") && !transfers.installing("steam:1"));
    }

    #[test]
    fn pedido_aceito_continua_com_a_loja() {
        let mut transfers = Transfers::default();
        transfers.begin("steam:1");
        assert!(transfers.installing("steam:1") && transfers.download("steam:1").is_none());
        transfers.set_from_stores(HashMap::from([("steam:1".to_string(), download(0.1))]));
        transfers.finish("steam:1");
        assert!(transfers.installing("steam:1") && !transfers.is_ours("steam:1"));
        assert!(!transfers.stop("steam:1"));
        transfers.set_from_stores(HashMap::new());
        assert!(!transfers.installing("steam:1"));
    }

    #[test]
    fn parar_avisa_quem_baixa_e_o_fim_limpa() {
        let mut transfers = Transfers::default();
        let cancel = transfers.begin("epic:a");
        transfers.progress("epic:a", download(0.5));
        assert!(transfers.stop("epic:a") && cancel.load(Ordering::Relaxed));
        transfers.finish("epic:a");
        assert!(!transfers.installing("epic:a"));
        transfers.progress("epic:a", download(0.6));
        assert!(!transfers.installing("epic:a"), "um andamento atrasado não ressuscita o pedido");
    }
}
