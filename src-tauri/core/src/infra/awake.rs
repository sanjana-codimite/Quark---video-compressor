use std::sync::mpsc;

/// Keeps the PC awake until dropped.
///
/// Windows ties this setting to one thread, and async tasks can move between
/// threads, so a dedicated thread owns it.
pub struct StayAwake {
    _stop: mpsc::Sender<()>,
}

impl StayAwake {
    pub fn start() -> Self {
        let (stop, wait) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let _awake = keepawake::Builder::default()
                .idle(true)
                .reason("Processing a video")
                .app_name("Quark")
                .app_reverse_domain("io.github.sanjana-codimite.quark")
                .create();
            let _ = wait.recv(); // returns when StayAwake is dropped
        });
        Self { _stop: stop }
    }
}
