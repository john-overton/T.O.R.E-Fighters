//! User-supplied engine artwork. Runtime bytes, separate from retail palettes.
use std::{io::Read, path::PathBuf};
use tore_formats::aircraft::AircraftId;

pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
impl Image {
    fn parse(bytes: &[u8]) -> crate::AppResult<Self> {
        if bytes.len() < 16 || &bytes[..8] != b"TORErgba" {
            return Err("invalid engine material header".into());
        }
        let width = u32::from_le_bytes(bytes[8..12].try_into()?);
        let height = u32::from_le_bytes(bytes[12..16].try_into()?);
        if !(1..=2048).contains(&width)
            || !(1..=2048).contains(&height)
            || bytes.len() != 16 + width as usize * height as usize * 4
        {
            return Err("invalid engine material dimensions or byte count".into());
        }
        Ok(Self {
            width,
            height,
            pixels: bytes[16..].to_vec(),
        })
    }
    pub fn load() -> crate::AppResult<Option<Self>> {
        let mut roots = Vec::new();
        if let Some(path) = std::env::var_os("TORE_ASSET_DIR") {
            roots.push(PathBuf::from(path));
        } else {
            if let Some(parent) = std::env::current_exe()?.parent() {
                roots.push(parent.join("assets"));
            }
            roots.push(std::env::current_dir()?.join("assets"));
            roots.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
        }
        for root in roots {
            let path = root.join("aircraft/engine-texture.rgba");
            match std::fs::File::open(&path) {
                Ok(file) => {
                    let mut bytes = Vec::new();
                    file.take(16 + 2048 * 2048 * 4 + 1)
                        .read_to_end(&mut bytes)?;
                    return Self::parse(&bytes).map(Some);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        log::warn!("Engine material not installed; retaining original nozzle presentation");
        Ok(None)
    }
    pub fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
        let size = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("User engine material"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.width * 4),
                rows_per_image: Some(self.height),
            },
            size,
        );
        texture.create_view(&Default::default())
    }
}

/// The identity whose shape an aircraft draws for the nozzle tables: the
/// F/A-18C shares the F/A-18D's `F18.SH` (VAR-1, 2026-12-18); every other
/// variant has its own shape and, until reviewed, no table.
fn shape_owner(id: AircraftId) -> AircraftId {
    match id.source() {
        AircraftId::F18c => AircraftId::F18,
        // The F-5E desert and forest shapes are drawn in the F-5E rig's
        // addresses (`variant_rebase`, VAR-3a), so its nozzle table applies.
        AircraftId::F5ee | AircraftId::F5ev => AircraftId::F5E,
        AircraftId::M2000e => AircraftId::M2000,
        other => other,
    }
}
pub fn nozzle(id: AircraftId, address: usize) -> bool {
    match shape_owner(id) {
        AircraftId::F18 => {
            crate::aircraft_animation::part(address) == crate::aircraft_animation::Part::Nozzle
        }
        AircraftId::Rafale => {
            crate::rafale_animation::part(address) == crate::rafale_animation::Part::Nozzle
        }
        // VAR-3b (2026-12-18): the desert Rafale C's and the Rafale M's four
        // nozzle faces, from their own shapes' tables.
        AircraftId::RafaleE | AircraftId::RafaleF => {
            crate::rafale_animation::nozzle_of(shape_owner(id), address)
        }
        AircraftId::F14 => matches!(address, 0x48a6 | 0x48d5 | 0x48fc | 0x491b),
        AircraftId::X31 => address == 0x29f7,
        // VAR-3b (2026-12-18): the X-31 skins' single exit disc (F31E.SH 0x2d01,
        // subtype 0x44; F31F.SH 0x28ea and F31V.SH 0x3428, subtype 0x64).
        AircraftId::F31e => address == 0x2d01,
        AircraftId::F31f => address == 0x28ea,
        AircraftId::F31v => address == 0x3428,
        AircraftId::Mig29 => matches!(address, 0x468b | 0x46a6 | 0x46d7 | 0x4706),
        AircraftId::Su27 => matches!(address, 0x2117 | 0x22fe),
        AircraftId::Mig21 => address == 0x22e8,
        // M20.SH: the one hexagonal exit disc at y -44 (subtype 0x64), the
        // single M53 nozzle (M2K-4; docs/formats/aircraft-control-surfaces.md).
        AircraftId::M2000 => address == 0x3794,
        // F15E.SH: the two nozzle exit rings at y -61 (subtype 0x64): the right
        // octagon 0x3d2e with its top cap 0x3d94, and the left 0x3d55 with its
        // lower plate 0x3d79 (F15E-4; docs/formats/aircraft-control-surfaces.md).
        AircraftId::F15E => matches!(address, 0x3d2e | 0x3d55 | 0x3d79 | 0x3d94),
        // GRI.SH: the octagon and the hexagon that make the one exit disc at
        // y -61 (GRI-4; docs/formats/aircraft-control-surfaces.md).
        AircraftId::Gripen => crate::gripen_animation::NOZZLE.contains(&address),
        // F5E.SH: the two nozzle exit octagons at y -48 (subtype 0x6c): the
        // left 0x42a6 (x -5 to -1) and the right 0x4454 (x 1 to 5), the two
        // J85 nozzles (F5E-4; docs/formats/aircraft-control-surfaces.md).
        AircraftId::F5E => matches!(address, 0x42a6 | 0x4454),
        // MF1.SH: the one Atar 9K-50 exit disc at y -42, two half discs either
        // side of x = 0 (subtype 0x64; MF1-4, docs/formats/aircraft-control-surfaces.md).
        AircraftId::Mf1 => crate::mf1_animation::nozzle(address),
        // TOR.SH: the two nozzle exit octagons at y -24 (subtype 0x64), left
        // 0x3e90 and right 0x3eb7 (TOR-4; docs/formats/aircraft-control-surfaces.md).
        AircraftId::Tornado => matches!(address, 0x3e90 | 0x3eb7),
        // F111.SH: the two nozzle exit octagons at y -36 (subtype 0x64), the
        // left one in both windings (0x1c77, 0x1fe8) and the right in one
        // (0x23ad; F111-3, docs/formats/aircraft-variety.md).
        AircraftId::F111 => crate::f111_animation::NOZZLE.contains(&address),
        AircraftId::Mig23 => matches!(address, 0x34af | 0x34d6),
        AircraftId::Su35 => matches!(address, 0x2aee | 0x366c | 0x3690 | 0x3a9b | 0x3af0),
        AircraftId::A4E
        | AircraftId::Su25
        | AircraftId::F22
        | AircraftId::F22n
        | AircraftId::Faxx => false,
        _ => false,
    }
}
/// Reviewed round, afterburning outlet families. F-22 deliberately excluded.
pub fn outlet_count(id: AircraftId) -> usize {
    match shape_owner(id) {
        AircraftId::X31
        | AircraftId::F31e
        | AircraftId::F31f
        | AircraftId::F31v
        | AircraftId::Mig21
        | AircraftId::Mig23
        | AircraftId::M2000
        | AircraftId::Mf1 => 1,
        // One RM12, one nozzle (GRI-4; the record's engine count is 1).
        AircraftId::Gripen => 1,
        AircraftId::A4E
        | AircraftId::Su25
        | AircraftId::F22
        | AircraftId::F22n
        | AircraftId::Faxx => 0,
        AircraftId::F18
        | AircraftId::Rafale
        | AircraftId::RafaleE
        | AircraftId::RafaleF
        | AircraftId::F14
        | AircraftId::Mig29
        | AircraftId::Su27
        | AircraftId::Su35
        | AircraftId::F15E
        | AircraftId::F5E
        | AircraftId::F111
        | AircraftId::Tornado => 2,
        _ => 0,
    }
}
pub fn outlet_group(id: AircraftId, positions: &[[f32; 3]]) -> usize {
    usize::from(outlet_count(id) == 2 && positions.iter().map(|p| p[0]).sum::<f32>() > 0.)
}
pub fn heat(s: &crate::flight::State) -> f32 {
    if !s.engine || s.fuel <= 0. {
        0.
    } else if s.afterburner_active() {
        1.
    } else {
        s.throttle.clamp(0., 1.) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_single_outlets_share_uv_bounds_and_excluded_planes_never_match() {
        for id in [
            AircraftId::Mig21,
            AircraftId::Mig23,
            AircraftId::X31,
            AircraftId::M2000,
            AircraftId::Gripen,
            AircraftId::Mf1,
        ] {
            assert_eq!(outlet_count(id), 1);
            assert_eq!(outlet_group(id, &[[-1., 0., 0.]]), 0);
            assert_eq!(outlet_group(id, &[[1., 0., 0.]]), 0);
        }
        for id in [
            AircraftId::Mig29,
            AircraftId::Su27,
            AircraftId::Su35,
            AircraftId::F15E,
            AircraftId::F5E,
            AircraftId::F111,
            AircraftId::Tornado,
        ] {
            assert_eq!(outlet_count(id), 2);
            assert_eq!(outlet_group(id, &[[-1., 0., 0.]]), 0);
            assert_eq!(outlet_group(id, &[[1., 0., 0.]]), 1);
        }
        for id in [
            AircraftId::F22,
            AircraftId::F22n,
            AircraftId::Su25,
            AircraftId::A4E,
        ] {
            assert_eq!(outlet_count(id), 0);
            assert!((0..65536).all(|address| !nozzle(id, address)));
        }
    }
    #[test]
    fn bounded_image_and_power() {
        let mut bytes = b"TORErgba".to_vec();
        bytes.extend(1u32.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        bytes.extend([255, 0, 255, 255]);
        assert_eq!(Image::parse(&bytes).unwrap().pixels, [255, 0, 255, 255]);
        assert!(Image::parse(&bytes[..19]).is_err());
        bytes[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Image::parse(&bytes).is_err());
        let mut s =
            crate::flight::State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        for power in [0., 0.25, 0.5, 1.] {
            s.throttle = power;
            assert_eq!(heat(&s), power as f32);
        }
        s.throttle = 0.96;
        s.burner = true;
        assert_eq!(heat(&s), 1.);
        s.burner = false;
        assert_eq!(heat(&s), 0.96);
        s.engine = false;
        assert_eq!(heat(&s), 0.);
        s.engine = true;
        s.fuel = 0.;
        assert_eq!(heat(&s), 0.);
        assert!(!nozzle(AircraftId::A4E, 0x29f7));
    }
}
