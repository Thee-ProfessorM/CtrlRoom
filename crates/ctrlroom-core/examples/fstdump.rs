fn main() {
    for a in std::env::args().skip(1) {
        let b = std::fs::read(&a).unwrap();
        println!("{a}: {:?}", ctrlroom_core::fst::parse(&b));
    }
}
