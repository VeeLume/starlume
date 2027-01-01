//! A spoken warning: two rising tones and the words, in Windows' own English
//! voice, on this computer. No network.
//!
//! Some 100 kB each. Whoever warns makes its own when its switch goes on and
//! lets go of it with that.

/// 16 bit, one channel.
pub(crate) struct Sound {
    rate: u32,
    samples: Vec<i16>,
}

impl Sound {
    /// Two rising tones and the words; the tones alone where Windows has no
    /// English voice.
    pub(crate) fn make(words: &str) -> Self {
        let words = spoken(words);
        let rate = words.as_ref().map_or(22_050, |w| w.rate);
        let mut samples = tones(rate);
        if let Some(words) = words {
            samples.extend(loud(trimmed(&words.samples)));
        }
        // A breath before it comes again.
        samples.extend(std::iter::repeat_n(0, rate as usize / 6));
        Self { rate, samples }
    }

    /// Waits until it is over. Whether Windows played it.
    pub(crate) fn play(&self, volume: u8) -> bool {
        platform::play(&self.wav(volume))
    }

    fn wav(&self, volume: u8) -> Vec<u8> {
        let gain = f32::from(volume.min(100)) / 100.0;
        let bytes = self.samples.len() as u32 * 2;
        let mut out = Vec::with_capacity(44 + bytes as usize);
        out.extend(b"RIFF");
        out.extend((36 + bytes).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16_u32.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(self.rate.to_le_bytes());
        out.extend((self.rate * 2).to_le_bytes());
        out.extend(2_u16.to_le_bytes());
        out.extend(16_u16.to_le_bytes());
        out.extend(b"data");
        out.extend(bytes.to_le_bytes());
        for s in &self.samples {
            out.extend(((f32::from(*s) * gain) as i16).to_le_bytes());
        }
        out
    }

    fn from_wav(wav: &[u8]) -> Option<Self> {
        let word = |at: usize| Some(u16::from_le_bytes(wav.get(at..at + 2)?.try_into().ok()?));
        let long = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
        let (mut at, mut rate) = (12, None);
        while let Some(size) = long(at + 4) {
            let (name, body) = (&wav[at..at + 4], at + 8);
            if name == b"fmt " {
                let plain = (word(body)?, word(body + 2)?, word(body + 14)?) == (1, 1, 16);
                rate = plain.then(|| long(body + 4)).flatten();
            } else if name == b"data" {
                let end = (body + size as usize).min(wav.len());
                let samples = (wav[body..end].as_chunks::<2>().0.iter())
                    .map(|b| i16::from_le_bytes(*b))
                    .collect();
                return Some(Self {
                    rate: rate?,
                    samples,
                });
            }
            at = body + size as usize + size as usize % 2;
        }
        None
    }
}

fn tones(rate: u32) -> Vec<i16> {
    let (long, gap) = (0.16, 0.05);
    let one = (0..(long * rate as f32) as usize).scan(0.0_f32, |turn, n| {
        let t = n as f32 / rate as f32 / long;
        *turn += std::f32::consts::TAU * (600.0 + 700.0 * t) / rate as f32;
        // Soft at both ends, or it clicks.
        let edge = (t.min(1.0 - t) * 12.0).min(1.0);
        // A little of the tone above it, to cut through the engines.
        Some(((turn.sin() * 0.75 + (*turn * 2.0).sin() * 0.25) * edge * 22_000.0) as i16)
    });
    let one: Vec<i16> = (one.chain(std::iter::repeat_n(0, (gap * rate as f32) as usize))).collect();
    [one.as_slice(), &one].concat()
}

/// Without the silence around it.
fn trimmed(samples: &[i16]) -> &[i16] {
    let heard = |s: &i16| s.unsigned_abs() > 300;
    let from = samples.iter().position(heard).unwrap_or(0);
    let to = samples.iter().rposition(heard).map_or(0, |n| n + 1);
    samples.get(from..to).unwrap_or(&[])
}

fn loud(samples: &[i16]) -> impl Iterator<Item = i16> + '_ {
    let most = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    let gain = 30_000.0 / f32::from(most.max(1));
    samples.iter().map(move |s| (f32::from(*s) * gain) as i16)
}

/// The words in Windows' own English voice; `None` without one.
fn spoken(words: &str) -> Option<Sound> {
    match platform::voice(words) {
        Ok(wav) => Sound::from_wav(&wav?),
        Err(e) => {
            tracing::info!("tones only, no voice: {e}");
            None
        }
    }
}

#[cfg(windows)]
mod platform {
    use windows::Media::SpeechSynthesis::SpeechSynthesizer;
    use windows::Storage::Streams::DataReader;
    use windows::core::HSTRING;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};

    /// Plays a WAV file and waits until it is over.
    pub fn play(wav: &[u8]) -> bool {
        // SAFETY: with SND_MEMORY the pointer is a whole WAV file in memory,
        // and SND_SYNC returns only once it is no longer read.
        let played = unsafe {
            PlaySoundW(
                wav.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_MEMORY | SND_SYNC | SND_NODEFAULT,
            )
        };
        played != 0
    }

    /// The words as a WAV file; `None` without an English voice.
    pub fn voice(words: &str) -> windows::core::Result<Option<Vec<u8>>> {
        let mut english = None;
        for voice in SpeechSynthesizer::AllVoices()? {
            if voice.Language()?.to_string().starts_with("en") {
                english = Some(voice);
                break;
            }
        }
        let Some(voice) = english else {
            return Ok(None);
        };
        let speaker = SpeechSynthesizer::new()?;
        speaker.SetVoice(&voice)?;
        let stream = (speaker.SynthesizeTextToStreamAsync(&HSTRING::from(words))?).get()?;
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.get()?;
        let mut wav = vec![0; size as usize];
        reader.ReadBytes(&mut wav)?;
        Ok(Some(wav))
    }
}

#[cfg(not(windows))]
mod platform {
    //! Windows-only, like the game: the others only have to build.
    pub fn play(_: &[u8]) -> bool {
        false
    }
    pub fn voice(_: &str) -> Result<Option<Vec<u8>>, &'static str> {
        Err("no voice on this system")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_survives_its_file() {
        let sound = Sound {
            rate: 16_000,
            samples: vec![0, 1000, -1000, 30_000],
        };
        let half = Sound::from_wav(&sound.wav(50)).unwrap();
        assert_eq!(
            (half.rate, half.samples),
            (16_000, vec![0, 500, -500, 15_000])
        );
        assert!(Sound::from_wav(b"RIFF").is_none());
    }

    #[test]
    fn silence_around_the_words_goes() {
        assert_eq!(trimmed(&[0, 5, 900, 0, -800, 3]), [900, 0, -800]);
        assert!(trimmed(&[0, 0]).is_empty());
    }

    /// Writes them to `STARLUME_SOUND` to listen to.
    #[test]
    #[ignore = "needs a voice of Windows and STARLUME_SOUND"]
    fn windows_says_it() {
        let all = ["S C M!", "Pull up!", "No air! Helmet!"].map(|words| {
            let said = spoken(words).expect("an English voice");
            assert!(trimmed(&said.samples).len() > said.rate as usize / 4);
            Sound::make(words)
        });
        for one in &all {
            println!(
                "{} Hz, {:.2} s",
                one.rate,
                one.samples.len() as f32 / one.rate as f32
            );
        }
        let rate = all[0].rate;
        let samples = all.map(|s| s.samples).concat();
        let wav = Sound { rate, samples }.wav(100);
        std::fs::write(std::env::var("STARLUME_SOUND").unwrap(), wav).unwrap();
    }
}
