//! Baixa as imagens dos resultados para uma pasta temporária.
use super::Product;
use crate::{
    media,
    model::{Art, ArtKind},
    storage::Storage,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const WORKERS: usize = 6;

/// A capa de cada produto, avisando conforme chegam. Bloqueia.
pub fn covers(storage: &Storage, products: &[Product], done: impl Fn(&str, PathBuf) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(products.len()) {
            scope.spawn(|| {
                while let Some(product) = products.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(path) = fetch(storage, &product.id, &product.art, ArtKind::Cover) {
                        done(&product.id, path);
                    }
                }
            });
        }
    });
}

/// O fundo de um produto, baixado só quando ele aparece grande. Bloqueia.
pub fn hero(storage: &Storage, product: &Product) -> Option<PathBuf> {
    fetch(storage, &product.id, &product.art, ArtKind::Hero)
}

fn fetch(storage: &Storage, id: &str, art: &Art, kind: ArtKind) -> Option<PathBuf> {
    let dir = storage.shop_dir().join(id);
    art.urls(kind).iter().find_map(|url| media::save(&dir, kind.name(), url).ok())
}
