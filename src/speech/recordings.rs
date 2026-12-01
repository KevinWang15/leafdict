use soloud::{AudioExt, LoadExt, Soloud, audio::WavStream};
use std::{
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

const KEEP_WARM: Duration = Duration::from_secs(8);
type Playback = Result<(), String>;

struct Request {
    data: Vec<u8>,
    done: mpsc::Sender<Playback>,
}

#[derive(Clone, Default)]
pub struct RecordingPlayer(Arc<Mutex<Option<mpsc::Sender<Request>>>>);

impl gpui::Global for RecordingPlayer {}

impl RecordingPlayer {
    pub(crate) fn play(&self, data: Vec<u8>) -> Playback {
        let (done, result) = mpsc::channel();
        {
            let mut worker = self.0.lock().map_err(|_| "Audio worker unavailable")?;
            if worker.is_none() {
                let (send, receive) = mpsc::channel();
                thread::Builder::new()
                    .name("Leafdict audio".into())
                    .spawn(move || run(receive))
                    .map_err(|err| format!("Cannot start audio: {err}"))?;
                *worker = Some(send);
            }
            if worker
                .as_ref()
                .unwrap()
                .send(Request { data, done })
                .is_err()
            {
                *worker = None;
                return Err("Audio worker stopped. Try again.".into());
            }
        }
        result.recv().map_err(|_| "Audio worker stopped")?
    }
}

fn run(receive: mpsc::Receiver<Request>) {
    let mut device = None;
    loop {
        let request = if device.is_some() {
            match receive.recv_timeout(KEEP_WARM) {
                Ok(request) => request,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    close(&mut device);
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else if let Ok(request) = receive.recv() {
            request
        } else {
            break;
        };
        let result = play(&mut device, &request.data);
        if result.is_err() {
            close(&mut device);
        }
        let _ = request.done.send(result);
    }
    close(&mut device);
}

fn close(device: &mut Option<Soloud>) {
    if let Some(output) = device.take() {
        unsafe { Soloud::delete(output) };
    }
}

fn play(device: &mut Option<Soloud>, data: &[u8]) -> Playback {
    let mut clip = WavStream::default();
    clip.load_mem(data)
        .map_err(|err| format!("Unsupported or damaged recording: {err}"))?;
    let duration = clip.length();
    if !duration.is_finite() || !(0.0..=120.0).contains(&duration) || duration == 0.0 {
        return Err("Recording is empty or exceeds two minutes".into());
    }
    let output = match device {
        Some(output) => output,
        None => device.insert(Soloud::default().map_err(|err| format!("No audio output: {err}"))?),
    };
    let voice = output.play(&clip);
    if voice.raw() == 0 {
        return Err("Could not start the recording".into());
    }
    let deadline = Instant::now() + Duration::from_secs_f64(duration + 3.);
    while output.is_valid_voice_handle(voice) {
        if Instant::now() > deadline {
            output.stop(voice);
            return Err("Recording playback timed out".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_recording_does_not_open_an_output() {
        let mut device = None;
        assert!(play(&mut device, b"not a recording").is_err());
        assert!(device.is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "run via tools/smoke_audio_linux.py with an isolated file output"]
    fn capture_cold_and_warm() {
        let audio = std::fs::read(std::env::var_os("LEAFDICT_AUDIO_TEST_CLIP").unwrap()).unwrap();
        let (send, receive) = mpsc::channel();
        let worker = thread::spawn(move || run(receive));
        for _ in 0..2 {
            let (done, reply) = mpsc::channel();
            send.send(Request {
                data: audio.clone(),
                done,
            })
            .unwrap();
            reply.recv_timeout(Duration::from_secs(8)).unwrap().unwrap();
        }
        drop(send);
        worker.join().unwrap();
    }
}
