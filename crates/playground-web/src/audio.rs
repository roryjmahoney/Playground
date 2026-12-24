//! Lightweight Web Audio synthesizer for crisp tactile game feedback.

use std::cell::RefCell;

use playground_core::SoundCue;
use web_sys::{AudioContext, OscillatorType};

thread_local! {
    static AUDIO_CTX: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
}

fn with_ctx<F: FnOnce(&AudioContext)>(f: F) {
    AUDIO_CTX.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = AudioContext::new().ok();
        }
        if let Some(ctx) = slot.as_ref() {
            let _ = ctx.resume();
            f(ctx);
        }
    });
}

pub fn play_cue(cue: SoundCue, enabled: bool) {
    if !enabled {
        return;
    }
    let (freq, end_freq, dur, gain_peak, kind) = match cue {
        SoundCue::Move => (290.0, 220.0, 0.055, 0.045, OscillatorType::Triangle),
        SoundCue::Capture => (240.0, 120.0, 0.09, 0.06, OscillatorType::Sawtooth),
        SoundCue::Score => (520.0, 740.0, 0.11, 0.055, OscillatorType::Triangle),
        SoundCue::Bounce => (380.0, 300.0, 0.05, 0.04, OscillatorType::Sine),
        SoundCue::PowerUp => (440.0, 880.0, 0.22, 0.06, OscillatorType::Triangle),
        SoundCue::Clear => (480.0, 960.0, 0.16, 0.06, OscillatorType::Sine),
        SoundCue::Invalid => (150.0, 110.0, 0.12, 0.05, OscillatorType::Square),
        SoundCue::Victory => (523.25, 783.99, 0.28, 0.065, OscillatorType::Triangle),
        SoundCue::Defeat => (220.0, 110.0, 0.26, 0.065, OscillatorType::Sawtooth),
        SoundCue::Tick => (680.0, 620.0, 0.025, 0.025, OscillatorType::Sine),
    };

    with_ctx(|ctx| {
        let now = ctx.current_time();
        let Ok(osc) = ctx.create_oscillator() else {
            return;
        };
        let Ok(gain) = ctx.create_gain() else {
            return;
        };
        osc.set_type(kind);
        let _ = osc.frequency().set_value_at_time(freq, now);
        let _ = osc
            .frequency()
            .exponential_ramp_to_value_at_time(end_freq, now + dur);
        let _ = gain.gain().set_value_at_time(0.0001, now);
        let _ = gain
            .gain()
            .linear_ramp_to_value_at_time(gain_peak, now + 0.01);
        let _ = gain
            .gain()
            .exponential_ramp_to_value_at_time(0.0001, now + dur);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start_with_when(now);
        let _ = osc.stop_with_when(now + dur + 0.02);
    });
}
