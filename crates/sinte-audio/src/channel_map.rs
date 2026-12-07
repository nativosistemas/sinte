//! Escritura de frames estéreo en el formato y número de canales del dispositivo.
//!
//! 1 canal → `(L+R)/2`; 2 canales → L, R; más de 2 → L, R y silencio en el resto.

use cpal::FromSample;
use sinte_core::StereoFrame;

/// Convierte una muestra `f32` al tipo del dispositivo.
pub fn convert<T: FromSample<f32>>(x: f32) -> T {
    T::from_sample_(x)
}

/// Escribe un frame en las muestras de un frame del dispositivo (RT-safe).
pub fn write_frame<T: FromSample<f32>>(out: &mut [T], frame: StereoFrame) {
    match out {
        [] => {}
        [mono] => *mono = convert(frame.mono()),
        [l, r, rest @ ..] => {
            *l = convert(frame.l);
            *r = convert(frame.r);
            for sample in rest {
                *sample = convert(0.0);
            }
        }
    }
}

/// Rellena de silencio (equilibrio del formato: 0 en enteros con signo, punto medio en sin signo).
pub fn write_silence<T: FromSample<f32>>(out: &mut [T]) {
    for sample in out {
        *sample = convert(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_passthrough() {
        let mut out = [0.0_f32; 2];
        write_frame(&mut out, StereoFrame::new(0.5, -0.5));
        assert_eq!(out, [0.5, -0.5]);
    }

    #[test]
    fn mono_downmix() {
        let mut out = [0.0_f32; 1];
        write_frame(&mut out, StereoFrame::new(1.0, 0.0));
        assert_eq!(out, [0.5]);
    }

    #[test]
    fn extra_channels_are_silent() {
        let mut out = [9.0_f32; 4];
        write_frame(&mut out, StereoFrame::new(0.1, 0.2));
        assert_eq!(out, [0.1, 0.2, 0.0, 0.0]);
    }

    #[test]
    fn integer_formats() {
        let mut i = [0_i16; 2];
        write_frame(&mut i, StereoFrame::new(1.0, -1.0));
        assert_eq!(i[0], i16::MAX);
        assert!(i[1] <= -i16::MAX);
        let mut u = [0_u16; 3];
        write_frame(&mut u, StereoFrame::SILENCE);
        assert_eq!(u, [32_768; 3]);
    }

    #[test]
    fn empty_frame_is_noop() {
        let mut out: [f32; 0] = [];
        write_frame(&mut out, StereoFrame::new(1.0, 1.0));
    }

    #[test]
    fn silence_uses_equilibrium() {
        let mut u = [0_u16; 2];
        write_silence(&mut u);
        assert_eq!(u, [32_768; 2]);
    }
}
