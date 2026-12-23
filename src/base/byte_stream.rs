// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Fixed-width integer I/O. A short read poisons every subsequent read; seeking does not clear it.
#[derive(Default, Debug, Clone, Copy)]
pub enum Endian {
    #[default]
    Little,
    Big,
}
mod sealed {
    pub trait Sealed {}
}
pub trait Integer: sealed::Sealed + Copy + Default {
    const WIDTH: usize;
    fn decode(bytes: &[u8], order: Endian) -> Self;
    fn encode(self, out: &mut Vec<u8>, order: Endian);
    fn byte_swapped(self) -> Self;
}
macro_rules! integers{($($t:ty),*)=>{$(impl sealed::Sealed for $t{}impl Integer for $t{
 const WIDTH:usize=std::mem::size_of::<Self>();fn decode(b:&[u8],order:Endian)->Self{match order{Endian::Little=>Self::from_le_bytes(b.try_into().unwrap()),Endian::Big=>Self::from_be_bytes(b.try_into().unwrap())}}
 fn encode(self,out:&mut Vec<u8>,order:Endian){out.extend(match order{Endian::Little=>self.to_le_bytes(),Endian::Big=>self.to_be_bytes()})}
 fn byte_swapped(self)->Self{self.swap_bytes()}})*}}
integers!(u8, i8, u16, i16, u32, i32, u64, i64, usize, isize);
pub fn byte_swapped<T: Integer>(n: T) -> T {
    n.byte_swapped()
}
pub struct ByteReader<'a> {
    bytes: &'a [u8],
    order: Endian,
    position: usize,
    ok: bool,
}
impl<'a> ByteReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self::with_order(bytes, Endian::Little)
    }
    pub fn with_order(bytes: &'a [u8], order: Endian) -> Self {
        Self {
            bytes,
            order,
            position: 0,
            ok: true,
        }
    }
    pub fn read<T: Integer>(&mut self) -> T {
        let b = self.read_bytes(T::WIDTH);
        if self.ok {
            T::decode(b, self.order)
        } else {
            T::default()
        }
    }
    pub fn read_bytes(&mut self, n: usize) -> &'a [u8] {
        if !self.ok || n > self.remaining() {
            self.ok = false;
            return &[];
        }
        let start = self.position;
        self.position += n;
        &self.bytes[start..self.position]
    }
    pub fn seek(&mut self, pos: usize) {
        if pos > self.bytes.len() {
            self.ok = false
        } else {
            self.position = pos
        }
    }
    pub fn skip(&mut self, n: usize) {
        self.read_bytes(n);
    }
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.position
    }
    pub fn ok(&self) -> bool {
        self.ok
    }
    pub fn position(&self) -> usize {
        self.position
    }
    pub fn at_end(&self) -> bool {
        self.remaining() == 0
    }
}
#[derive(Default)]
pub struct ByteWriter {
    bytes: Vec<u8>,
    order: Endian,
}
impl ByteWriter {
    pub fn new(order: Endian) -> Self {
        Self {
            bytes: vec![],
            order,
        }
    }
    pub fn write<T: Integer>(&mut self, n: T) -> &mut Self {
        n.encode(&mut self.bytes, self.order);
        self
    }
    pub fn write_bytes(&mut self, b: &[u8]) -> &mut Self {
        self.bytes.extend_from_slice(b);
        self
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.bytes)
    }
}
