// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cutefish's tailored UAX #14 pair table. Offsets are UTF-16 code units.
use icu_properties::{
    CodePointMapData, CodePointSetData,
    props::{EastAsianWidth as E, ExtendedPictographic, GeneralCategory as G, LineBreak as L},
};
#[allow(clippy::upper_case_acronyms)]
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Class {
    OP,
    CL,
    Cpc,
    QU,
    Pi,
    Pf,
    GL,
    NS,
    EX,
    SY,
    IS,
    PR,
    PO,
    NU,
    AL,
    HL,
    ID,
    IN,
    HY,
    BA,
    BB,
    B2,
    ZW,
    CM,
    WJ,
    H2,
    H3,
    JL,
    JV,
    JT,
    RI,
    CB,
    EB,
    EM,
    ZWJ,
    SA,
    SG,
    SP,
    CR,
    LF,
    BK,
}
use Class::*;
#[derive(Clone, Copy)]
enum Action {
    PB,
    DB,
    IB,
    CI,
    CP,
    HH,
    W,
}
use Action::*;
#[rustfmt::skip]
const PAIR:[[Action;34];34]=[
  [PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, CP, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB],
  [DB, PB, PB, IB, IB, PB, IB, PB, PB, PB, PB, DB, DB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, PB, PB, PB, PB, DB, DB, IB, IB, IB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [IB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, PB, CI, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB],
  [PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB, CP, PB, PB, PB, PB, PB, PB, PB, PB, PB, PB],
  [IB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, PB, CI, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB],
  [IB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, PB, CI, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, DB, DB, IB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, DB, IB, IB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, IB, IB, IB, IB, IB, IB, IB, DB, DB, PB, CI, PB, IB, IB, IB, IB, IB, DB, DB, IB, IB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, IB, IB, IB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [W, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [W, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [W, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, DB, IB, CI, CI, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [HH, PB, PB, IB, IB, PB, HH, IB, PB, PB, PB, HH, HH, IB, HH, HH, HH, IB, IB, IB, HH, HH, PB, CI, PB, HH, HH, HH, HH, HH, HH, DB, DB, DB],
  [HH, PB, PB, IB, IB, PB, HH, IB, PB, PB, PB, HH, HH, HH, HH, HH, HH, IB, IB, IB, HH, HH, PB, CI, PB, HH, HH, HH, HH, HH, HH, DB, DB, DB],
  [IB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, PB, CI, PB, IB, IB, IB, IB, IB, IB, DB, IB, IB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, DB, DB, DB, DB, IB, IB, IB, DB, PB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [IB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, IB, IB, IB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [IB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, IB, PB, CI, PB, IB, IB, IB, IB, IB, IB, IB, IB, IB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, IB, IB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, IB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, IB, IB, IB, IB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, IB, IB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, IB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, DB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, IB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, DB, PB, PB, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, IB],
  [DB, PB, PB, IB, IB, PB, IB, IB, PB, PB, PB, DB, IB, DB, DB, DB, DB, IB, IB, IB, DB, DB, PB, CI, PB, DB, DB, DB, DB, DB, DB, DB, DB, DB],
];
fn class(c: char) -> Class {
    match CodePointMapData::<L>::new().get(c) {
        L::OP => OP,
        L::CL => CL,
        L::QU => QU,
        L::GL => GL,
        L::NS => NS,
        L::EX => EX,
        L::SY => SY,
        L::IS => IS,
        L::PR => PR,
        L::PO => PO,
        L::NU => NU,
        L::AL => AL,
        L::HL => HL,
        L::ID => ID,
        L::IN => IN,
        L::HY => HY,
        L::BA => BA,
        L::BB => BB,
        L::B2 => B2,
        L::ZW => ZW,
        L::CM => CM,
        L::WJ => WJ,
        L::H2 => H2,
        L::H3 => H3,
        L::JL => JL,
        L::JV => JV,
        L::JT => JT,
        L::RI => RI,
        L::CB => CB,
        L::EB => EB,
        L::EM => EM,
        L::ZWJ => ZWJ,
        L::SA => SA,
        L::SG => SG,
        L::SP => SP,
        L::CR => CR,
        L::LF => LF,
        L::BK => BK,
        L::CP => Cpc,
        L::CJ => NS,
        L::NL => BK,
        L::VF | L::VI => CM,
        _ => AL,
    }
}
#[derive(Clone, Copy)]
enum NumberAction {
    Non,
    Start,
    Continue,
    Break,
}
use NumberAction::*;
#[rustfmt::skip]
const NUM:[[NumberAction;6];6]=[
    [Non,Start,Start,Start,Non,Non],[Non,Start,Continue,Continue,Non,Non],
    [Non,Start,Start,Continue,Non,Non],[Break,Break,Break,Continue,Continue,Continue],
    [Break,Break,Break,Continue,Continue,Continue],[Break,Continue,Break,Break,Break,Break]];
fn number_kind(c: Class, g: G) -> usize {
    match c {
        AL if g == G::MathSymbol => 4,
        PR | PO => 1,
        OP | HY => 2,
        NU => 3,
        SY | IS => 4,
        CL | Cpc => 5,
        _ => 0,
    }
}
pub struct BreakAttributes {
    pub line_break: Vec<bool>,
    pub breakable_space: Vec<bool>,
}
pub fn break_attributes(text: &str) -> BreakAttributes {
    let n = text.encode_utf16().count();
    let mut breaks = vec![false; n + 1];
    let mut spaces = breaks.clone();
    let mut last = LF;
    let mut cls = last;
    let mut previous = '\n';
    let mut num_start = 0;
    let mut num_last = 0;
    let mut pos = 0;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let mut next = class(ch);
        let cat = CodePointMapData::<G>::new().get(ch);
        // Unicode White_Space excluding decomposition type <noBreak>.
        spaces[pos] = ch.is_whitespace() && !matches!(ch, '\u{00a0}' | '\u{2007}' | '\u{202f}');
        if (H2..=JT).contains(&next) || (('\u{3130}'..='\u{318f}').contains(&ch) && next == ID) {
            next = AL
        } else {
            if next == SA && matches!(cat, G::NonspacingMark | G::SpacingMark) {
                next = CM
            }
            if next == CM && (last == ZW || last >= SP) {
                next = AL
            }
        }
        if next == QU {
            if cat == G::InitialPunctuation
                && matches!(last, BK | CR | LF | OP | QU | Pi | Pf | GL | SP | ZW)
            {
                next = Pi
            } else if cat == G::FinalPunctuation
                && matches!(
                    chars.peek().copied().map(class).unwrap_or(LF),
                    SP | GL | WJ | CL | QU | Pi | Pf | Cpc | EX | IS | SY | BK | CR | LF | ZW
                )
            {
                next = Pf
            }
        }
        let mut update = true;
        if last >= CR {
            breaks[pos] = last > CR || next != LF;
            if matches!(next, CM | ZWJ) {
                cls = AL;
                update = false
            }
        } else if next >= SP {
            update = next > SP
        } else if matches!(next, CM | ZWJ) && last != ZW && last < SP {
            update = false
        } else if last != ZWJ {
            let curr = number_kind(next, cat);
            match NUM[num_last][curr] {
                Break => {
                    breaks[num_start + 1..pos].fill(false);
                    num_last = 0;
                }
                Non => num_last = 0,
                Start => {
                    num_start = pos + ch.len_utf16() - 1;
                    num_last = curr
                }
                Continue => num_last = curr,
            }
            if next == RI && last == RI {
                next = SP
            } else if !(next == EM
                && CodePointMapData::<G>::new().get(previous) == G::Unassigned
                && CodePointSetData::new::<ExtendedPictographic>().contains(previous))
            {
                if cls >= SA {
                    cls = AL
                }
                let row = if matches!(cls, CM | ZWJ) { AL } else { cls };
                let col = if next >= ZWJ { AL } else { next };
                match PAIR[row as usize][col as usize] {
                    DB => breaks[pos] = true,
                    IB => breaks[pos] = last == SP,
                    CI => {
                        breaks[pos] = last == SP;
                        update = last == SP
                    }
                    CP => update = last == SP,
                    HH => breaks[pos] = last != HL,
                    W => {
                        breaks[pos] = last == SP
                            || matches!(
                                CodePointMapData::<E>::new().get(ch),
                                E::Fullwidth | E::Wide | E::Halfwidth
                            )
                    }
                    PB => {}
                }
            }
        }
        if update {
            cls = next;
            previous = ch
        }
        last = next;
        pos += ch.len_utf16();
    }
    if matches!(NUM[num_last][0], Break) {
        breaks[num_start + 1..n].fill(false)
    }
    breaks[0] = false;
    if n > 0 {
        breaks[n] = true
    }
    BreakAttributes {
        line_break: breaks,
        breakable_space: spaces,
    }
}
/// Soft break opportunities including Cutefish's extra break after whitespace.
pub fn line_breaks(text: &str) -> Vec<bool> {
    let BreakAttributes {
        mut line_break,
        breakable_space,
    } = break_attributes(text);
    for i in 1..line_break.len().saturating_sub(1) {
        if breakable_space[i - 1] && !breakable_space[i] {
            line_break[i] = true
        }
    }
    line_break
}
