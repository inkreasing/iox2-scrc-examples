use std::{
    mem::MaybeUninit,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Duration,
};

#[repr(C)]
struct ShmMgmt {
    counter: AtomicUsize,
    allocator_cells: [MaybeUninit<PayloadData>; 1024],
}

#[derive(Debug, Default, Clone, Copy)]
#[repr(C)]
struct PayloadData {
    x: i32,
}

struct ForceSend<T>(T);

unsafe impl<T> Send for ForceSend<T> {}

fn main() -> Result<(), Box<dyn core::error::Error>> {
    // create new shared memory (publisher)
    let shm_base_publisher: *mut ShmMgmt = Box::into_raw(Box::new(ShmMgmt {
        counter: AtomicUsize::new(0),
        allocator_cells: [MaybeUninit::uninit(); 1024],
    }));

    let shm_ref_publisher: &AtomicUsize = unsafe { &(*shm_base_publisher).counter };

    // open data segment of publisher
    let shm_base_subscriber: *const ShmMgmt = shm_base_publisher;

    let shm_ref_subscriber: &AtomicUsize = unsafe { &(*shm_base_subscriber).counter };

    let base_publisher = ForceSend(shm_base_publisher);

    let publish_handle = thread::spawn(move || {
        // force it to actually move the wrapper into the closure
        let base_publisher = base_publisher;
        for n in 0..10 {
            let payload = PayloadData { x: n };
            let write_idx = shm_ref_publisher.load(Ordering::Relaxed);
            unsafe {
                let write_ptr = &raw mut (*base_publisher.0).allocator_cells[write_idx];
                // cast away the MaybeUninit
                write_ptr.cast::<PayloadData>().write(payload);
            }
            shm_ref_publisher.fetch_add(1, Ordering::Release);
            println!("send payload: {payload:?}");

            std::thread::sleep(Duration::from_millis(400));
        }
    });

    let base_subscriber = ForceSend(shm_base_subscriber);

    let subscribe_handle = thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        // force it to actually move the wrapper into the closure
        let base_subscriber = base_subscriber;
        for _ in 0..10 {
            let mut read_idx = 0;
            while read_idx == 0 {
                read_idx = shm_ref_subscriber.load(Ordering::Acquire);
            }
            read_idx -= 1;
            let received = unsafe {
                // pointer is non_null and valid
                let read_pointer = &raw const (*base_subscriber.0).allocator_cells[read_idx];
                // was initialized by the writer since the counter was at that value
                read_pointer.read().assume_init()
            };

            println!("subscriber received: {:?}", received);

            std::thread::sleep(Duration::from_millis(400));
        }
    });

    publish_handle.join().unwrap();
    subscribe_handle.join().unwrap();

    unsafe { _ = Box::from_raw(shm_base_publisher) };

    Ok(())
}
