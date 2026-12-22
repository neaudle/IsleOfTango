//! Core Audio output for the original procedural ambience. Queue buffers
//! belong to Core Audio. The callback owns the oscillator and filter state.
use std::{
    cell::UnsafeCell,
    ffi::c_void,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};

use super::actions::Cue;

const RATE: u32 = 24_000;
const SAMPLES: usize = 512;
type Queue = *mut c_void;

#[repr(C)]
struct Format {
    rate: f64,
    format: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

// Only the prefix is used. Core Audio allocates the complete buffer.
#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *mut f32,
    bytes: u32,
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(
        format: *const Format,
        callback: unsafe extern "C" fn(*mut c_void, Queue, *mut Buffer),
        context: *mut c_void,
        run_loop: *const c_void,
        mode: *const c_void,
        flags: u32,
        queue: *mut Queue,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: Queue, size: u32, buffer: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(
        queue: Queue,
        buffer: *mut Buffer,
        count: u32,
        descriptions: *const c_void,
    ) -> i32;
    fn AudioQueueStart(queue: Queue, time: *const c_void) -> i32;
    fn AudioQueueDispose(queue: Queue, immediate: u8) -> i32;
}

struct Mixer {
    rng: u32,
    frame: u32,
    low: f32,
    slow: f32,
    lap: f32,
    damped: f32,
    gain: [f32; 3],
    shelter: f32,
    cue: u32,
    cue_frame: u32,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            rng: 0x4621_a36b,
            frame: 0,
            low: 0.,
            slow: 0.,
            lap: 0.,
            damped: 0.,
            gain: [0.; 3],
            shelter: 0.,
            cue: 0,
            cue_frame: 0,
        }
    }
}

impl Mixer {
    fn render(&mut self, samples: &mut [f32], gain: [f32; 3], shelter: f32) {
        // Compute the slow wave envelopes once per buffer. The gain ramps
        // per sample so a room change or speed key cannot cause a click.
        let seconds = self.frame as f32 / RATE as f32;
        let swell = 0.5 + 0.28 * (seconds * 0.91).sin() + 0.22 * (seconds * 1.29).sin();
        let lap = (0.5 + 0.5 * (seconds * 4.7).sin()).powi(3);
        self.frame = (self.frame + samples.len() as u32) % (RATE * 3600);
        for sample in samples {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            let noise = (self.rng >> 16) as f32 / 32768. - 1.;
            self.low += 0.07 * (noise - self.low);
            self.slow += 0.008 * (noise - self.slow);
            self.lap += 0.23 * (noise - self.lap);
            for (current, target) in self.gain.iter_mut().zip(gain) {
                *current += 0.00025 * (target - *current);
                if *current < 0.000001 && target == 0. {
                    *current = 0.;
                }
            }
            self.shelter += 0.00025 * (shelter - self.shelter);
            let air = 3. * self.slow + 0.3 * self.low;
            let surf = swell * (2.5 * self.low + 0.25 * noise);
            let harbor = lap * (self.lap - self.low);
            let mix = self.gain[0] * air + self.gain[1] * surf + self.gain[2] * harbor;
            self.damped += 0.045 * (mix - self.damped);
            *sample = mix + self.shelter * (self.damped - mix) + self.action(noise);
        }
    }
    fn action(&mut self, noise: f32) -> f32 {
        let (duration, pitch, grit) = match self.cue >> 16 {
            1 => (0.085, 70., 0.7),
            2 => (0.105, 135., 0.24),
            3 => (0.22, 185., 0.33),
            4 => (0.14, 310., 0.37),
            5 => (0.28, 48., 0.8),
            _ => return 0.,
        };
        let t = self.cue_frame as f32 / RATE as f32;
        self.cue_frame += 1;
        if t >= duration {
            self.cue = 0;
            return 0.;
        }
        let envelope = (t / 0.008).min(1.) * (1. - t / duration).powi(2);
        let tone = (std::f32::consts::TAU * t * pitch * (1. - t)).sin();
        let texture = noise * 0.35 + self.low * 1.5;
        let gain = (self.cue & 0xffff) as f32 / 65535.;
        0.22 * gain * envelope * (tone * (1. - grit) + texture * grit)
    }
}

struct Context {
    targets: [AtomicU32; 4],
    cue: AtomicU32,
    mixer: UnsafeCell<Mixer>,
}

pub(super) struct Output {
    queue: Queue,
    context: *mut Context,
}

impl Output {
    pub(super) fn open() -> Result<Self, i32> {
        let format = Format {
            rate: f64::from(RATE),
            format: u32::from_be_bytes(*b"lpcm"),
            flags: 1 | 8, // Float and packed, native byte order on macOS.
            packet_bytes: 4,
            packet_frames: 1,
            frame_bytes: 4,
            channels: 1,
            bits: 32,
            reserved: 0,
        };
        let context = Box::into_raw(Box::new(Context {
            targets: [const { AtomicU32::new(0) }; 4],
            cue: AtomicU32::new(0),
            mixer: UnsafeCell::new(Mixer::default()),
        }));
        let mut queue = null_mut();
        // The context stays allocated until synchronous queue disposal.
        unsafe {
            let status = AudioQueueNewOutput(
                &format,
                refill,
                context.cast(),
                null(),
                null(),
                0,
                &mut queue,
            );
            if status != 0 {
                drop(Box::from_raw(context));
                return Err(status);
            }
            let output = Self { queue, context };
            for _ in 0..3 {
                let mut buffer = null_mut();
                check(AudioQueueAllocateBuffer(
                    queue,
                    (SAMPLES * 4) as u32,
                    &mut buffer,
                ))?;
                check(fill(&*context, queue, buffer))?;
            }
            check(AudioQueueStart(queue, null()))?;
            Ok(output)
        }
    }

    pub(super) fn play(&self, cue: Cue, gain: f32) {
        let context = unsafe { &*self.context };
        context
            .cue
            .store(((cue as u32) << 16) | (gain * 65535.) as u32, Relaxed);
    }

    pub(super) fn stop_cue(&self) {
        let context = unsafe { &*self.context };
        context.cue.store(1, Relaxed);
    }

    pub(super) fn set(&self, gain: [f32; 3], sheltered: bool) {
        // The main thread only touches atomics after the queue starts.
        let context = unsafe { &*self.context };
        for (target, value) in
            context
                .targets
                .iter()
                .zip([gain[0], gain[1], gain[2], f32::from(u8::from(sheltered))])
        {
            target.store(value.to_bits(), Relaxed);
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // Immediate disposal synchronizes with callbacks. If disposal fails,
        // keep their context allocated.
        unsafe {
            if AudioQueueDispose(self.queue, 1) == 0 {
                drop(Box::from_raw(self.context));
            }
        }
    }
}

fn check(status: i32) -> Result<(), i32> {
    if status == 0 { Ok(()) } else { Err(status) }
}

unsafe extern "C" fn refill(context: *mut c_void, queue: Queue, buffer: *mut Buffer) {
    // Core Audio serializes callbacks for this queue.
    unsafe {
        fill(&*context.cast::<Context>(), queue, buffer);
    }
}

unsafe fn fill(context: &Context, queue: Queue, buffer: *mut Buffer) -> i32 {
    // The queue gives this invocation exclusive use of the returned buffer.
    unsafe {
        let samples = std::slice::from_raw_parts_mut((*buffer).data, SAMPLES);
        let [wind, surf, harbor, shelter] = context
            .targets
            .each_ref()
            .map(|value| f32::from_bits(value.load(Relaxed)));
        let mixer = &mut *context.mixer.get();
        // One mailbox slot keeps skipped frames and fast playback from
        // building a queue of old actions.
        let cue = context.cue.swap(0, Relaxed);
        if cue != 0 {
            mixer.cue = cue;
            mixer.cue_frame = 0;
        }
        mixer.render(samples, [wind, surf, harbor], shelter);
        (*buffer).bytes = (SAMPLES * 4) as u32;
        AudioQueueEnqueueBuffer(queue, buffer, 0, null())
    }
}
