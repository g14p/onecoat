//! Prints a flow.xml as OneCoat reads it, one paragraph per line (for comparing with the phone's
//! reader).
//!
//!     cargo run --example flow_dump -- flow.xml

fn main() {
    let path = std::env::args().nth(1).expect("a flow.xml");
    let f = onecoat_viewer::flow::read(&std::fs::read(path).expect("readable"));
    println!("{:?}", (f.default_face, f.default_size_pt, f.margins));
    for (i, p) in f.paragraphs.iter().enumerate() {
        println!("{i}\t{p:?}");
    }
}
