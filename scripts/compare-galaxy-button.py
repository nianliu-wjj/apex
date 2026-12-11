"""Compare five pairs of captured Galaxy button images; counts are diagnostic, not acceptance."""
import argparse
from pathlib import Path

from PIL import Image, ImageChops

STATES = ("default", "hover", "pressed", "focus", "space")


def compare(chrome_dir, apex_dir):
    report = []
    sheet = None
    for index, state in enumerate(STATES):
        with Image.open(chrome_dir / f"chrome-{state}.png") as image:
            chrome = image.convert("RGB")
        with Image.open(apex_dir / f"apex-{state}.ppm") as image:
            apex = image.convert("RGB")
        if index == 0:
            width, height = chrome.size
            sheet = Image.new("RGB", (width * len(STATES), height * 2))
        if chrome.size != (width, height) or apex.size != (width, height):
            raise ValueError(f"{state}: captured dimensions differ")
        sheet.paste(chrome, (index * width, 0))
        sheet.paste(apex, (index * width, height))
        red, green, blue = ImageChops.difference(chrome, apex).split()
        largest = ImageChops.lighter(ImageChops.lighter(red, green), blue)
        histogram = largest.histogram()
        report.append((state, width * height - histogram[0], sum(histogram[4:]), largest.getextrema()[1]))
    return sheet, report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("chrome", type=Path)
    parser.add_argument("apex", type=Path)
    parser.add_argument("output_png", type=Path)
    args = parser.parse_args()
    try:
        sheet, report = compare(args.chrome, args.apex)
        with args.output_png.open("xb") as output:
            sheet.save(output, format="PNG")
    except (ValueError, OSError) as error:
        parser.exit(1, f"{error}\n")
    print("state,rgb_changed_pixels,channel_difference_gt_3_pixels,max_channel_difference")
    for line in report:
        print(*line, sep=",")


if __name__ == "__main__":
    main()
