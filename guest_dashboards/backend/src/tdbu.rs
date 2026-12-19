use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TdbuError {
    #[error("top and bottom positions must be between 0 and 100")]
    OutOfRange,
    #[error("bottom position ({bottom}) cannot be greater than top position ({top})")]
    InvertedRails { top: u8, bottom: u8 },
}

/// Convert Motionblinds TDBU Combined HA attributes (`absolute_position` center and `width`)
/// into `(top, bottom)` window coordinates where `0` = bottom sill, `100` = top header.
pub fn from_ha_attrs(abs_pos: f64, width: f64) -> (u8, u8) {
    let w = width.clamp(0.0, 100.0);
    let c = abs_pos.clamp(0.0, 100.0);
    let top = (c + w / 2.0).round().clamp(0.0, 100.0) as u8;
    let bottom = (c - w / 2.0).round().clamp(0.0, 100.0) as u8;
    if bottom > top {
        (bottom, bottom)
    } else {
        (top, bottom)
    }
}

/// Convert desired `(top, bottom)` rail positions (`0` = bottom, `100` = top, `bottom <= top`)
/// into collision-safe integer `(absolute_position, width)` for `motion_blinds.set_absolute_position`.
///
/// Motionblinds validates `abs_pos - width/2 >= 0` and `abs_pos + width/2 <= 100`.
/// For odd widths (e.g. `top=100, bottom=25`, `width=75`), naive rounding can violate the rail
/// boundary and cause the blind to reject the command. Clamping `abs_pos` to
/// `[ceil(width / 2), 100 - ceil(width / 2)]` guarantees valid commands for every `(top, bottom)`.
pub fn to_ha_command(top: u8, bottom: u8) -> Result<(u8, u8), TdbuError> {
    if top > 100 || bottom > 100 {
        return Err(TdbuError::OutOfRange);
    }
    if bottom > top {
        return Err(TdbuError::InvertedRails { top, bottom });
    }

    let width = top - bottom;
    let half_ceil = width.div_ceil(2);
    let min_abs = half_ceil;
    let max_abs = 100 - half_ceil;

    let raw_abs = ((top as u16 + bottom as u16) / 2) as u8;
    let abs_pos = raw_abs.clamp(min_abs, max_abs);

    Ok((abs_pos, width))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_collision_safe(abs_pos: u8, width: u8) {
        let half = width as f64 / 2.0;
        let top = abs_pos as f64 + half;
        let bottom = abs_pos as f64 - half;
        assert!(
            bottom >= 0.0 && top <= 100.0,
            "Collision unsafe: abs={abs_pos}, width={width} => bottom={bottom}, top={top}"
        );
    }

    #[test]
    fn test_standard_presets() {
        // Open (both bars at top)
        let (abs, w) = to_ha_command(100, 100).unwrap();
        assert_eq!((abs, w), (100, 0));
        assert_eq!(from_ha_attrs(abs as f64, w as f64), (100, 100));

        // Open at bottom
        let (abs, w) = to_ha_command(0, 0).unwrap();
        assert_eq!((abs, w), (0, 0));
        assert_eq!(from_ha_attrs(abs as f64, w as f64), (0, 0));

        // Fully closed
        let (abs, w) = to_ha_command(100, 0).unwrap();
        assert_eq!((abs, w), (50, 100));
        assert_eq!(from_ha_attrs(abs as f64, w as f64), (100, 0));

        // Privacy (bottom half covered)
        let (abs, w) = to_ha_command(50, 0).unwrap();
        assert_eq!((abs, w), (25, 50));
        assert_eq!(from_ha_attrs(abs as f64, w as f64), (50, 0));
    }

    #[test]
    fn test_odd_widths_are_collision_safe() {
        let cases = [(100, 25), (75, 0), (100, 99), (1, 0), (63, 12)];
        for (top, bottom) in cases {
            let (abs, w) = to_ha_command(top, bottom).unwrap();
            assert_eq!(w, top - bottom);
            assert_collision_safe(abs, w);
        }
    }

    #[test]
    fn test_exhaustive_valid_pairs_are_collision_safe() {
        for bottom in 0..=100u8 {
            for top in bottom..=100u8 {
                let (abs, w) = to_ha_command(top, bottom).unwrap();
                assert_eq!(w, top - bottom);
                assert_collision_safe(abs, w);
            }
        }
    }

    #[test]
    fn test_invalid_inputs_rejected() {
        assert_eq!(to_ha_command(101, 0), Err(TdbuError::OutOfRange));
        assert_eq!(to_ha_command(50, 101), Err(TdbuError::OutOfRange));
        assert_eq!(
            to_ha_command(40, 60),
            Err(TdbuError::InvertedRails {
                top: 40,
                bottom: 60
            })
        );
    }
}
