#![no_std]
#![no_main]
bootloader::entry_point!(main);
fn cell(row:usize,col:usize)->u16{unsafe{(0xb8000 as *const u16).add(row*80+col).read_volatile()}}
fn main(_info:&'static bootloader::BootInfo)->!{
 blog_os::init();blog_os::vga_buffer::init_shell();
 blog_os::vga_buffer::show_status(123,45);
 for i in 0..40{blog_os::println!("Scroll line {}",i);}
 assert_eq!(cell(0,2)as u8,b'R');assert_eq!(cell(1,0)as u8,b'T');assert_eq!(cell(2,0)as u8,b'-');
 blog_os::vga_buffer::draw_input("help",2);
 for(i,b)in b"rust> help".iter().enumerate(){assert_eq!(cell(24,i)as u8,*b);}
 blog_os::vga_buffer::clear_console();blog_os::vga_buffer::draw_input("",0);
 assert_eq!(cell(3,0)as u8,b'r');assert_eq!(cell(24,0)as u8,b' ');assert_eq!(cell(0,2)as u8,b'R');
 blog_os::serial_println!("[ok] shell header, scrolling, prompt redraw and clear");
 blog_os::exit_qemu(blog_os::QemuExitCode::Success);blog_os::halt_loop()
}
#[panic_handler]
fn panic(info:&core::panic::PanicInfo)->!{blog_os::test_panic_handler(info)}
