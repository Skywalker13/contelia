/* Contelia
 * Copyright (C) 2025-2026  Mathieu Schroeter <mathieu@schroetersa.ch>
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

use anyhow::Result;
use core::time::Duration;
use rodio::cpal;
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{DeviceSinkBuilder, MixerDeviceSink};
use rodio::{play, source::EmptyCallback};
use std::io::BufReader;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::FileReader;

pub struct Player {
    device_sink: Option<MixerDeviceSink>,
    device_lost: Arc<AtomicBool>,
    player: Option<rodio::Player>,
    volume: f32,
}

impl Player {
    pub fn new() -> Result<Self> {
        Ok(Self {
            device_sink: None,
            device_lost: Default::default(),
            player: None,
            volume: 0.2,
        })
    }

    fn open_sink<E>(on_error: E) -> Option<MixerDeviceSink>
    where
        E: FnMut(cpal::StreamError) + Send + Clone + 'static,
    {
        let try_open = |builder: DeviceSinkBuilder| {
            builder
                .with_error_callback(on_error.clone())
                .open_sink_or_fallback()
        };

        /* Try with the default device */
        match DeviceSinkBuilder::from_default_device().and_then(&try_open) {
            Ok(sink) => return Some(sink),
            Err(e) => eprintln!("Sortie par défaut indisponible : {e}"),
        }

        /* 2. Otherwise, try with the next one */
        cpal::default_host()
            .output_devices()
            .ok()?
            .filter(|dev| {
                dev.description()
                    .map(|d| d.driver().is_some_and(|driver| driver != "null"))
                    .unwrap_or(false)
            })
            .find_map(|dev| DeviceSinkBuilder::from_device(dev).and_then(&try_open).ok())
    }

    pub fn play<F>(
        &mut self,
        audio: FileReader,
        reload: bool,
        position: Option<Duration>,
        end_cb: F,
    ) -> Result<(), Box<dyn std::error::Error>>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let end_cb = std::sync::Arc::new(end_cb);

        if reload || self.device_sink.is_none() || self.device_lost.load(Ordering::SeqCst) {
            println!("Load or reload the default sink after an hardware change");
            self.stop();

            let on_error = end_cb.clone();
            let lost = Arc::new(AtomicBool::new(false));
            self.device_lost = lost.clone();

            self.device_sink = Self::open_sink(move |err| {
                let harmless = matches!(err, cpal::StreamError::BufferUnderrun)
                    || err.to_string().contains("get_htstamp");

                if !harmless && !lost.swap(true, Ordering::SeqCst) {
                    eprintln!("Audio error: {err}");
                    on_error();
                }
            });
        } else if let Some(player) = &self.player {
            player.stop();
        }

        if let Some(ref device_sink) = self.device_sink {
            let mixer = device_sink.mixer();
            let reader = BufReader::new(audio);
            let player = play(mixer, reader)?;

            player.append(EmptyCallback::new(Box::new(move || {
                println!("End of stream");
                end_cb();
            })));

            /* Continue at position */
            if let Some(position) = position {
                if position > Duration::from_millis(0) {
                    player.try_seek(position)?;
                    println!("Seek to the position: {:?}", position);
                }
            }

            player.set_volume(self.volume);
            self.player = Some(player);
        } else {
            eprintln!("No default stream found");
            end_cb();
        }

        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(player) = &self.player {
            player.stop();
        }

        self.player = None;
        self.device_sink = None;
    }

    pub fn toggle_pause(&self) {
        if let Some(player) = &self.player {
            if player.is_paused() {
                player.play();
            } else {
                player.pause();
            }
        }
    }

    pub fn is_paused(&self) -> bool {
        match &self.player {
            Some(player) => player.is_paused(),
            None => false,
        }
    }

    pub fn get_position(&self) -> Duration {
        match &self.player {
            Some(player) => player.get_pos(),
            None => Duration::from_secs(0),
        }
    }

    pub fn get_volume(&self) -> usize {
        match &self.player {
            Some(player) => (player.volume() * 10.0).round() as usize,
            None => 0,
        }
    }

    pub fn set_volume(&mut self, volume: usize) {
        let mut volume: f32 = volume as f32;
        if volume < 1.0 {
            volume = 1.0;
        } else if volume > 10.0 {
            volume = 10.0;
        }
        self.volume = volume / 10.0;

        if let Some(player) = &self.player {
            player.set_volume(self.volume);
        }
    }

    pub fn volume_up(&mut self) {
        if let Some(player) = &self.player {
            let mut volume = player.volume();
            if volume < 1.0 {
                volume = volume + 0.1;
            }
            self.volume = volume;
            player.set_volume(self.volume);
        }
    }

    pub fn volume_down(&mut self) {
        if let Some(player) = &self.player {
            let mut volume = player.volume();
            if volume > 0.2 {
                volume = volume - 0.1;
            }
            self.volume = volume;
            player.set_volume(self.volume);
        }
    }
}
