// Structural test data only. No machine code, engine, credentials or runnable stub.
export function nativeImageFixture() {
  const image = Buffer.alloc(1024);
  image.write("MZ");
  image.writeUInt32LE(128, 0x3c);
  image.write("PE", 128);
  image.writeUInt16LE(0x8664, 132);
  image.writeUInt16LE(1, 134);
  image.writeUInt16LE(240, 148);
  image.writeUInt16LE(2, 150);
  image.writeUInt16LE(0x20b, 152);
  image.writeUInt32LE(4096, 168);
  const section = 152 + 240;
  image.writeUInt32LE(4096, section + 12);
  image.writeUInt32LE(512, section + 16);
  image.writeUInt32LE(512, section + 20);
  image.writeUInt32LE(0x20000000, section + 36);
  return image;
}
