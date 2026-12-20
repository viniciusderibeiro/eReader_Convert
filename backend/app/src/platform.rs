//! Ajustes específicos de plataforma do WebView.

/// Desliga os atalhos de navegador do WebView2 (Ctrl+P imprimir, Ctrl+F buscar, F5 recarregar,
/// Ctrl+Shift+S captura etc.). Sem isso, o WebView2 trata Ctrl+P antes do JavaScript e a paleta
/// de comandos não abre.
#[cfg(windows)]
pub fn disable_browser_accelerators(window: &tauri::WebviewWindow) {
    let result = window.with_webview(|webview| {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
        use windows_core::Interface;
        // SAFETY (único `unsafe` do projeto): chamadas COM documentadas do WebView2 sobre objetos
        // válidos pertencentes ao Tauri. `with_webview` executa este bloco na thread da
        // interface, como o WebView2 exige. Nenhum ponteiro é guardado nem desreferenciado à mão;
        // as interfaces são liberadas pelo `Drop` do windows-core.
        #[allow(unsafe_code)]
        let outcome = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.Settings())
                .and_then(|settings| settings.cast::<ICoreWebView2Settings3>())
                .and_then(|settings| settings.SetAreBrowserAcceleratorKeysEnabled(false))
        };
        if let Err(e) = outcome {
            tracing::warn!("não foi possível desligar os atalhos do WebView2: {e}");
        }
    });
    if let Err(e) = result {
        tracing::warn!("WebView indisponível: {e}");
    }
}

#[cfg(not(windows))]
pub fn disable_browser_accelerators(_window: &tauri::WebviewWindow) {}
