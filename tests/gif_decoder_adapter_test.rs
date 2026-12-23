// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::gif_decoder::GifDecoder;
#[test]
fn composited_frames_match_upstream_argb_and_rewind() {
    let data =
        b"GIF89a\x01\0\x01\0\x80\0\0\xff\0\0\0\0\0\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0\x3b";
    let mut d = GifDecoder::new();
    assert!(d.open(data));
    assert_eq!((d.width(), d.height(), d.loop_count()), (1, 1, -1));
    let (p, ms) = d.next_frame().unwrap();
    assert_eq!(p, &[0xffff0000]);
    assert_eq!(ms, 100);
    assert!(d.next_frame().is_none());
    d.rewind();
    assert_eq!(d.next_frame().unwrap().0[0], 0xffff0000);
    assert!(!d.open(b"not a gif"));
}

#[test]
fn loop_extensions_after_the_first_descriptor_do_not_change_playback() {
    let first =
        b"GIF89a\x01\0\x01\0\x80\0\0\xff\0\0\0\0\0\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0";
    let loop_ext = b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x04\0\0";
    let mut data = first.to_vec();
    data.extend_from_slice(loop_ext);
    data.push(0x3b);
    let mut d = GifDecoder::new();
    assert!(d.open(&data));
    assert_eq!(d.loop_count(), -1);

    let mut front = first[..19].to_vec();
    front.extend_from_slice(loop_ext);
    front.extend_from_slice(&first[19..]);
    front.push(0x3b);
    let mut d = GifDecoder::new();
    assert!(d.open(&front));
    assert_eq!(d.loop_count(), 4);
}
