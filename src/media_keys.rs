use crate::model::Track;
use crossbeam_channel::Sender;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum MediaKeyCmd {
    Toggle,
    Play,
    Pause,
    Stop,
    Next,
    Prev,
    SeekTo(f64),
    SeekBy(f64),
}

pub struct MediaKeyService {
    controls: Option<MediaControls>,
}

impl MediaKeyService {
    pub fn new(tx: Sender<MediaKeyCmd>, hwnd: Option<*mut std::ffi::c_void>) -> Self {
        #[cfg(target_os = "windows")]
        let mut controls = if hwnd.is_some() {
            let config = PlatformConfig {
                dbus_name: "aizbik",
                display_name: "AIzbik",
                hwnd,
            };
            MediaControls::new(config).ok()
        } else {
            None
        };

        #[cfg(not(target_os = "windows"))]
        let mut controls = {
            let _ = hwnd;
            let config = PlatformConfig {
                dbus_name: "aizbik",
                display_name: "AIzbik",
                hwnd: None,
            };
            MediaControls::new(config).ok()
        };
        if let Some(ctrl) = controls.as_mut() {
            let _ = ctrl.attach(move |event: MediaControlEvent| {
                let cmd = match event {
                    MediaControlEvent::Toggle => Some(MediaKeyCmd::Toggle),
                    MediaControlEvent::Play => Some(MediaKeyCmd::Play),
                    MediaControlEvent::Pause => Some(MediaKeyCmd::Pause),
                    MediaControlEvent::Stop => Some(MediaKeyCmd::Stop),
                    MediaControlEvent::Next => Some(MediaKeyCmd::Next),
                    MediaControlEvent::Previous => Some(MediaKeyCmd::Prev),
                    MediaControlEvent::SetPosition(pos) => {
                        Some(MediaKeyCmd::SeekTo(pos.0.as_secs_f64()))
                    }
                    MediaControlEvent::SeekBy(dir, dur) => {
                        let delta = dur.as_secs_f64();
                        Some(MediaKeyCmd::SeekBy(match dir {
                            souvlaki::SeekDirection::Forward => delta,
                            souvlaki::SeekDirection::Backward => -delta,
                        }))
                    }
                    _ => None,
                };
                if let Some(cmd) = cmd {
                    let _ = tx.send(cmd);
                }
            });
        }
        Self { controls }
    }

    pub fn set_metadata(&mut self, track: &Track) {
        if let Some(ctrl) = self.controls.as_mut() {
            let _ = ctrl.set_metadata(MediaMetadata {
                title: Some(track.display_title()),
                artist: Some(track.display_artist()),
                album: if track.album.is_empty() {
                    None
                } else {
                    Some(track.album.as_str())
                },
                duration: if track.duration_sec > 0 {
                    Some(Duration::from_secs(track.duration_sec))
                } else {
                    None
                },
                cover_url: None,
            });
        }
    }

    pub fn set_playback(&mut self, playing: bool, has_track: bool, pos_sec: f64) {
        if let Some(ctrl) = self.controls.as_mut() {
            let state = if !has_track {
                MediaPlayback::Stopped
            } else {
                let progress = Some(souvlaki::MediaPosition(Duration::from_secs_f64(
                    pos_sec.max(0.0),
                )));
                if playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                }
            };
            let _ = ctrl.set_playback(state);
        }
    }
}
