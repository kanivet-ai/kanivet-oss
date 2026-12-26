// A wide-gamut Mac display can affect the compositor before app.whenReady.
// Prevent accidental comparisons across different RGB spaces.
module.exports = function checkSRGB(bytes, name) {
  let tagged = false;
  for (let offset = 8; offset + 12 <= bytes.length; ) {
    const length = bytes.readUInt32BE(offset);
    const type = bytes.toString('ascii', offset + 4, offset + 8);
    if (type === 'sRGB') tagged = true;
    if (type === 'iCCP')
      throw Error(
        'Unexpected ICC profile in ' +
          name +
          '. Start Electron with --force-color-profile=srgb.',
      );
    if (type === 'IDAT') break;
    offset += 12 + length;
  }
  if (!tagged) throw Error('Missing sRGB tag in ' + name);
};
