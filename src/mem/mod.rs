use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

#[repr(C, align(16))]
struct BlockHeader {
    size: usize,
    next: *mut BlockHeader,
    is_free: bool,
    _pad: [u8; 7],
}

const _: () = assert!(core::mem::size_of::<BlockHeader>() == 16);

pub struct KernelHeap {
    inner: UnsafeCell<HeapInner>,
}

struct HeapInner {
    total_size: usize,
    free_list: *mut BlockHeader,
}

unsafe impl Sync for KernelHeap {}

#[global_allocator]
static ALLOCATOR: KernelHeap = KernelHeap {
    inner: UnsafeCell::new(HeapInner {
        total_size: 0,
        free_list: ptr::null_mut(),
    }),
};

pub unsafe fn init(start_addr: usize, size: usize) {
    let aligned_start = align_up(start_addr, 16);
    let usable = size.saturating_sub(aligned_start - start_addr);
    let hdr = aligned_start as *mut BlockHeader;
    (*hdr).size = usable - core::mem::size_of::<BlockHeader>();
    (*hdr).is_free = true;
    (*hdr).next = ptr::null_mut();

    let inner = &mut *ALLOCATOR.inner.get();
    inner.total_size = usable;
    inner.free_list = hdr;
}

#[inline]
const fn align_up(val: usize, align: usize) -> usize {
    (val + align - 1) & !(align - 1)
}

unsafe fn kmalloc_block(req_size: usize) -> *mut BlockHeader {
    let size = align_up(req_size.max(16), 16);
    let hdr_sz = core::mem::size_of::<BlockHeader>();
    let inner = &mut *ALLOCATOR.inner.get();
    let mut curr = inner.free_list;

    while !curr.is_null() {
        if (*curr).is_free && (*curr).size >= size {
            if (*curr).size >= size + hdr_sz + 16 {
                let next_block = (curr as usize + hdr_sz + size) as *mut BlockHeader;
                (*next_block).size = (*curr).size - size - hdr_sz;
                (*next_block).is_free = true;
                (*next_block).next = (*curr).next;
                (*curr).size = size;
                (*curr).next = next_block;
            }
            (*curr).is_free = false;
            return curr;
        }
        curr = (*curr).next;
    }
    ptr::null_mut()
}

unsafe impl GlobalAlloc for KernelHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = layout.size().max(1);
        let align = layout.align().max(8);
        let hdr_sz = core::mem::size_of::<BlockHeader>();

        let total = align_up(size, 16) + align + core::mem::size_of::<usize>();
        let hdr = kmalloc_block(total);
        if hdr.is_null() {
            return ptr::null_mut();
        }
        let payload_start = hdr as usize + hdr_sz;
        let user_addr = align_up(payload_start + core::mem::size_of::<usize>(), align);
        let backptr = (user_addr - core::mem::size_of::<usize>()) as *mut usize;
        *backptr = hdr as usize;
        user_addr as *mut u8
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        if ptr.is_null() {
            return;
        }
        let backptr = (ptr as usize - core::mem::size_of::<usize>()) as *const usize;
        let hdr = (*backptr) as *mut BlockHeader;
        if hdr.is_null() {
            return;
        }
        (*hdr).is_free = true;

        let inner = &mut *ALLOCATOR.inner.get();
        let mut curr = inner.free_list;
        while !curr.is_null() {
            if (*curr).is_free && !(*curr).next.is_null() && (*(*curr).next).is_free {
                (*curr).size += core::mem::size_of::<BlockHeader>() + (*(*curr).next).size;
                (*curr).next = (*(*curr).next).next;
            } else {
                curr = (*curr).next;
            }
        }
    }
}

pub fn total_bytes() -> usize {
    unsafe { (*ALLOCATOR.inner.get()).total_size }
}

pub fn free_bytes() -> usize {
    unsafe {
        let mut free_mem = 0;
        let mut curr = (*ALLOCATOR.inner.get()).free_list;
        while !curr.is_null() {
            if (*curr).is_free {
                free_mem += (*curr).size;
            }
            curr = (*curr).next;
        }
        free_mem
    }
}

pub fn used_bytes() -> usize {
    total_bytes().saturating_sub(free_bytes())
}

pub fn alloc_dma_aligned(size: usize, align: usize) -> *mut u8 {
    unsafe {
        let layout = Layout::from_size_align_unchecked(size, align.max(16));
        ALLOCATOR.alloc_zeroed(layout)
    }
}
