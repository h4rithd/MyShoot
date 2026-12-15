//! Memory for big screen images comes straight from the operating system
//! and goes straight back when the capture closes.
//!
//! The normal allocator keeps freed big blocks around for reuse (macOS keeps
//! hundreds of MB after a 5K capture), so the app would stay large after a
//! single screenshot. Blocks of 1 MB and more are mapped and unmapped
//! directly instead. Everything smaller uses the system allocator unchanged.

use std::alloc::{GlobalAlloc, Layout, System};

pub struct Alloc;

const BIG: usize = 1 << 20;

#[inline]
fn is_big(l: &Layout) -> bool {
    l.size() >= BIG && l.align() <= 4096
}

unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if is_big(&l) {
            map(l.size())
        } else {
            System.alloc(l)
        }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if is_big(&l) {
            map(l.size()) // fresh pages are already zero
        } else {
            System.alloc_zeroed(l)
        }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if is_big(&l) {
            unmap(p, l.size())
        } else {
            System.dealloc(p, l)
        }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new_size: usize) -> *mut u8 {
        let new = Layout::from_size_align_unchecked(new_size, l.align());
        if !is_big(&l) && !is_big(&new) {
            return System.realloc(p, l, new_size);
        }
        let q = self.alloc(new);
        if !q.is_null() {
            std::ptr::copy_nonoverlapping(p, q, l.size().min(new_size));
            self.dealloc(p, l);
        }
        q
    }
}

#[cfg(unix)]
unsafe fn map(size: usize) -> *mut u8 {
    let p = libc::mmap(
        std::ptr::null_mut(),
        size,
        libc::PROT_READ | libc::PROT_WRITE,
        libc::MAP_PRIVATE | libc::MAP_ANON,
        -1,
        0,
    );
    if p == libc::MAP_FAILED {
        std::ptr::null_mut()
    } else {
        p as *mut u8
    }
}

#[cfg(unix)]
unsafe fn unmap(p: *mut u8, size: usize) {
    libc::munmap(p as *mut libc::c_void, size);
}

#[cfg(windows)]
unsafe fn map(size: usize) -> *mut u8 {
    use windows_sys::Win32::System::Memory::{VirtualAlloc, MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE};
    VirtualAlloc(std::ptr::null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) as *mut u8
}

#[cfg(windows)]
unsafe fn unmap(p: *mut u8, _size: usize) {
    use windows_sys::Win32::System::Memory::{VirtualFree, MEM_RELEASE};
    VirtualFree(p as *mut std::ffi::c_void, 0, MEM_RELEASE);
}

#[cfg(test)]
mod tests {
    #[test]
    fn big_and_small_blocks() {
        let mut v: Vec<u8> = vec![7; 3 << 20];
        v[123] = 9;
        v.resize(5 << 20, 1);
        assert_eq!(v[123], 9);
        assert_eq!(v[(5 << 20) - 1], 1);
        v.truncate(10);
        v.shrink_to_fit();
        assert_eq!(v, vec![7, 7, 7, 7, 7, 7, 7, 7, 7, 7].iter().enumerate().map(|(i, x)| if i == 123 { 9 } else { *x }).collect::<Vec<u8>>());
        let s = vec![1u64; 100];
        assert_eq!(s.iter().sum::<u64>(), 100);
    }
}
