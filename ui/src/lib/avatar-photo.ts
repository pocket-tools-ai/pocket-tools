const AVATAR_PIXELS = 512;

/** A photo as the profile keeps it: its middle square, as a JPEG. */
export async function middleSquareAsJpegUrl(photo: File): Promise<string> {
	const picture = await createImageBitmap(photo);
	const side = Math.min(picture.width, picture.height);
	const left = (picture.width - side) / 2;
	const top = (picture.height - side) / 2;
	const canvas = document.createElement('canvas');
	canvas.width = canvas.height = AVATAR_PIXELS;
	canvas
		.getContext('2d')!
		.drawImage(
			picture,
			left,
			top,
			side,
			side,
			0,
			0,
			AVATAR_PIXELS,
			AVATAR_PIXELS,
		);
	return canvas.toDataURL('image/jpeg', 0.85);
}
