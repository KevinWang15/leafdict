use std::{
    io::{self, Write},
    process::{Command, Stdio},
};

pub fn mandarin(word: &str) -> bool {
    word.chars()
        .any(|ch| matches!(ch as u32, 0x3400..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af))
}

pub fn speak(word: &str) -> io::Result<()> {
    let mut command = voice_command(mandarin(word))?;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| io::Error::new(err.kind(), format!("Speech engine unavailable: {err}")))?;
    let sent = child.stdin.take().unwrap().write_all(word.as_bytes());
    let output = child.wait_with_output()?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(
            text.lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("Speech engine failed")
                .chars()
                .take(160)
                .collect::<String>(),
        ));
    }
    sent
}

#[cfg(target_os = "linux")]
fn voice_command(chinese: bool) -> io::Result<Command> {
    let mut command = Command::new("espeak-ng");
    command.args(["--stdin", "-v", if chinese { "cmn" } else { "en-us" }]);
    Ok(command)
}

#[cfg(target_os = "macos")]
fn voice_command(chinese: bool) -> io::Result<Command> {
    let listing = Command::new("/usr/bin/say").args(["-v", "?"]).output()?;
    let voices = String::from_utf8_lossy(&listing.stdout);
    let prefix = if chinese { "zh_CN" } else { "en_" };
    let name = voices
        .lines()
        .find_map(|line| {
            let (name, locale) = line
                .split('#')
                .next()?
                .trim()
                .rsplit_once(char::is_whitespace)?;
            locale.starts_with(prefix).then_some(name.trim_end())
        })
        .ok_or_else(|| {
            io::Error::other("Install a matching voice in macOS Spoken Content settings")
        })?;
    let mut command = Command::new("/usr/bin/say");
    command.args(["-v", name]);
    Ok(command)
}

#[cfg(target_os = "windows")]
fn voice_command(chinese: bool) -> io::Result<Command> {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("powershell.exe");
    command.creation_flags(0x08000000);
    command.env(
        "LEAFDICT_SPEECH_LANGUAGE",
        if chinese { "zh" } else { "en" },
    );
    command.args(["-NoProfile","-NonInteractive","-Command",r#"
$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Text.Encoding]::UTF8
Add-Type -AssemblyName System.Speech
$voice=New-Object System.Speech.Synthesis.SpeechSynthesizer
$installed=$voice.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $env:LEAFDICT_SPEECH_LANGUAGE } | Select-Object -First 1
if (-not $installed) { throw 'Install an English or Mandarin Windows speech voice for this word.' }
$voice.SelectVoice($installed.VoiceInfo.Name)
$voice.Speak([Console]::In.ReadToEnd())
"#]);
    Ok(command)
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn voice_command(_: bool) -> io::Result<Command> {
    Err(io::Error::other("No speech backend on this platform"))
}

pub fn play_recording(data: &[u8]) -> Result<(), String> {
    use soloud::{AudioExt, LoadExt, Soloud, audio::WavStream};
    let mut clip = WavStream::default();
    clip.load_mem(data)
        .map_err(|err| format!("Unsupported or damaged recording: {err}"))?;
    let duration = clip.length();
    if !duration.is_finite() || !(0.0..=120.0).contains(&duration) || duration == 0.0 {
        return Err("Recording is empty or exceeds two minutes".into());
    }
    let output = Soloud::default().map_err(|err| format!("No audio output: {err}"))?;
    let voice = output.play(&clip);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f64(duration + 3.);
    let mut result = Ok(());
    while output.is_valid_voice_handle(voice) {
        if std::time::Instant::now() > deadline {
            output.stop(voice);
            result = Err("Recording playback timed out".into());
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    drop(clip);
    unsafe { Soloud::delete(output) };
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_is_selected_by_headword_not_the_translation() {
        assert!(mandarin("綠茶"));
        assert!(mandarin("𠀀"));
        assert!(!mandarin("by the way"));
    }
}
