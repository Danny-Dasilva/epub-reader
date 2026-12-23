//! Print a book's contents, page names and links as the reader shows them.
fn main() {
    let path = std::env::args().nth(1).expect("usage: contents BOOK.epub");
    let book = reader_epub::parse_epub(&std::fs::read(path).unwrap()).unwrap();
    for entry in &book.navigation.contents {
        println!("{:3}:{:<4} {:6} {}{}", entry.chapter, entry.sentence, entry.bytes, "  ".repeat(entry.depth), entry.label);
    }
    for (index, name) in book.navigation.names.iter().enumerate() { println!("name {index}: {name}  <- {}", book.chapters[index].title); }
    println!("{} links, first: {:?}", book.navigation.links.len(), book.navigation.links.first());
}
