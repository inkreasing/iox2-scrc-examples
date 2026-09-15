#[derive(Debug, Clone, Copy)]
#[repr(C)]
struct PayloadData {
    x: i32,
}

fn main() -> Result<(), Box<dyn core::error::Error>> {
    let shm_name = c"/hypnotoad";
    let shm_size = 4096 * 10;
    let offset = 128;
    let payload = PayloadData { x: 123098 };

    // In Process 1: create new shared memory (publisher)
    // `Publisher::create()`
    let shm_fd_publisher =
        unsafe { libc::shm_open(shm_name.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o666) };
    unsafe { libc::ftruncate(shm_fd_publisher, shm_size) };

    // STORY CODE:
    // This does *not* create a rust allocation.
    // In later examples this does create an allocation, but only the size of the control block, not the whole mmap.
    // Address is stored in some global datastructure.
    let shm_base_publisher = unsafe {
        libc::mmap(
            core::ptr::null_mut(),
            shm_size as _,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            shm_fd_publisher,
            0,
        )
    };

    // In Process 2: open data segment of publisher (subscriber 1)
    // `Subscriber::open()`
    let shm_fd_subscriber_1 =
        unsafe { libc::shm_open(shm_name.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o666) };
    // STORY CODE:
    // Similar to the above this does not create a rust allocation.
    // Address is stored in some global datastructure.
    let shm_base_subscriber_1 = unsafe {
        libc::mmap(
            core::ptr::null_mut(),
            shm_size as _,
            libc::PROT_READ,
            libc::MAP_SHARED,
            shm_fd_subscriber_1,
            0,
        )
    };

    // In Process 3: open data segment of publisher (subscriber 2)
    let shm_fd_subscriber_2 =
        unsafe { libc::shm_open(shm_name.as_ptr(), libc::O_CREAT | libc::O_RDWR, 0o666) };
    // STORY CODE:
    // same as above, does not create an allocation, but the address is stored in a global datastructure.
    let shm_base_subscriber_2 = unsafe {
        libc::mmap(
            core::ptr::null_mut(),
            shm_size as _,
            libc::PROT_READ,
            libc::MAP_SHARED,
            shm_fd_subscriber_2,
            0,
        )
    };

    // Publisher writing data:
    // `Publisher::loan_uninit()`
    // STORY CODE:
    // creates a new writable rust allocation at shm_base_publisher + offset with the specified size.
    // Every access to this memory through another pointer is UB.
    // There is no aliasing between rust allocations, because the other mappings were not converted into rust allocations.
    let sample_mut: *mut PayloadData = inline_asm(shm_base_publisher, offset, size_of::<PayloadData>()) };

    // `SampleMutUninit::write_payload()`
    unsafe { sample_mut.write(payload) };

    // `SampleMut::send()` writes the offset to the payload in an internal lock-free queue
    // read-only sample is still available on sender side
    // STORY CODE:
    // this inline assembly block reallocates the allocation. The new allocation is read_only.
    // Accesses through the sample_mut pointer are now UB, since it was reallocated.
    // The content of the memory is not changed by the realloc.
    // The content of the memory is stored in the global datastructure together with the offset in the shared memory it came from.
    let sample: *const PayloadData = inline_asm(sample_mut, offset, size_of::<PayloadData>);
    drop(sample_mut);
    println!("send payload: {payload:?}");

    // Subscribers receiving data:
    // `Subscriber_1::receive()`;
    // Based on the offset this finds the correct memory content in the global datastructure.
    // It then creates a read-only rust allocation with these contents at the address shm_base_subscriber_2 + offset
    // with the size of the previously reallocated allocation.
    let sample_1: *const PayloadData = inline_asm(shm_base_subscriber_2, offset);
    println!("subscriber 1 received: {:?}", unsafe { &*sample_1 });

    // `Subscriber_2::receive()`;
    // STORY CODE:
    // Same as above.
    let sample_1: *const PayloadData = inline_asm(shm_base_subscriber_2, offset);
    println!("subscriber 2 received: {:?}", unsafe { &*sample_2 });

    // STORY CODE:
    // the three allocations are deallocated.
    inline_asm();
    unsafe { libc::shm_unlink(shm_name.as_ptr()) };

    Ok(())
}
