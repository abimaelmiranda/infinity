//! Os cookies que o app põe em um site e os que ele apaga.
use super::{Send, events::text};
use crate::{
    system::browser::{Cookie, Event},
    t,
};
use webview2_com::{GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::{HSTRING, Interface, w};

unsafe fn manager(view: &ICoreWebView2) -> windows::core::Result<ICoreWebView2CookieManager> {
    unsafe { view.cast::<ICoreWebView2_2>()?.CookieManager() }
}

pub(super) unsafe fn add(view: &ICoreWebView2, cookies: Vec<Cookie>) -> windows::core::Result<()> {
    unsafe {
        let manager = manager(view)?;
        for Cookie { host, name, value } in cookies {
            let (name, value, host) = (HSTRING::from(name), HSTRING::from(value), HSTRING::from(host));
            // Sem data de validade, some quando o motor fecha.
            let cookie = manager.CreateCookie(&name, &value, &host, w!("/"))?;
            cookie.SetIsHttpOnly(true)?;
            cookie.SetIsSecure(true)?;
            manager.AddOrUpdateCookie(&cookie)?;
        }
    }
    Ok(())
}

pub(super) unsafe fn forget(
    view: &ICoreWebView2,
    sites: &'static [&'static str],
    send: Send,
) -> windows::core::Result<()> {
    const TRIES: u8 = 5;
    unsafe { sweep(manager(view)?, sites, send, TRIES) }
}

/// O motor apaga depois de responder, e fechar a página antes disso deixaria o cookie lá. Por isso confere de novo
/// até não achar nenhum.
unsafe fn sweep(
    manager: ICoreWebView2CookieManager,
    sites: &'static [&'static str],
    send: Send,
    tries: u8,
) -> windows::core::Result<()> {
    let next = manager.clone();
    let handler = GetCookiesCompletedHandler::create(Box::new(move |status, list| {
        status?;
        let found = unsafe { delete(&next, list, sites)? };
        match (found, tries) {
            (false, _) => send(Event::Forgotten),
            (true, 0) => send(Event::Failed(t!("os cookies da conta não saíram").into())),
            (true, _) => unsafe { sweep(next, sites, send, tries - 1)? },
        }
        Ok(())
    }));
    // Sem endereço, vêm os de todos os sites.
    unsafe { manager.GetCookies(w!(""), &handler) }
}

/// `true` se havia algum para apagar.
unsafe fn delete(
    manager: &ICoreWebView2CookieManager,
    list: Option<ICoreWebView2CookieList>,
    sites: &[&str],
) -> windows::core::Result<bool> {
    let Some(list) = list else { return Ok(false) };
    let (mut count, mut found) = (0, false);
    unsafe {
        list.Count(&mut count)?;
        for index in 0..count {
            let cookie = list.GetValueAtIndex(index)?;
            let domain = text(|out| cookie.Domain(out));
            if sites.iter().any(|site| belongs(&domain, site)) {
                manager.DeleteCookie(&cookie)?;
                found = true;
            }
        }
    }
    Ok(found)
}

fn belongs(domain: &str, site: &str) -> bool {
    let domain = domain.trim_start_matches('.');
    domain.strip_suffix(site).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

#[cfg(test)]
mod tests {
    use super::belongs;

    #[test]
    fn so_o_site_e_seus_subdominios() {
        assert!(belongs(".epicgames.com", "epicgames.com"));
        assert!(belongs("store.epicgames.com", "epicgames.com"));
        assert!(!belongs("naoepicgames.com", "epicgames.com"));
        assert!(!belongs("epicgames.com.golpe.com", "epicgames.com"));
    }
}
