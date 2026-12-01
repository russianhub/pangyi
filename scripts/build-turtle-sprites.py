#!/usr/bin/env python3
"""Build the transparent desktop turtle sprites from the supplied 1774x887 reference.

Requires opencv-python-headless, numpy, and scipy. Usage:
    python scripts/build-turtle-sprites.py reference.png [preview.png]
Only the three desktop poses are sampled. The icon and labels are outside the crops.
"""
import sys
import zlib
from pathlib import Path

import cv2
import numpy as np
from scipy.spatial import Delaunay


WIDTH, HEIGHT, FRAMES = 182, 136, 37
SOURCE_WIDTH, SOURCE_HEIGHT = 340, 285
# Landmarks use the same coordinate grid as the three aligned reference crops.
FIXED = [(0, 0), (339, 0), (0, 284), (339, 284), (0, 143), (339, 143),
         (169, 0), (169, 284), (22, 237), (25, 189), (49, 120), (97, 82),
         (139, 65), (103, 152), (65, 155), (75, 205), (74, 249),
         (108, 266), (235, 273), (239, 254), (262, 260)]
MOVING = [
    [(193, 129), (135, 159), (120, 195), (134, 231), (194, 252),
     (248, 244), (280, 216), (269, 174), (229, 137), (187, 196),
     (258, 182), (232, 206), (116, 232), (166, 256)],
    [(216, 77), (164, 97), (143, 142), (160, 184), (218, 205),
     (274, 191), (299, 158), (289, 114), (255, 85), (212, 144),
     (279, 126), (256, 150), (150, 218), (187, 224)],
    [(254, 22), (207, 42), (184, 84), (197, 126), (249, 149),
     (305, 133), (327, 97), (317, 55), (293, 30), (249, 83),
     (310, 63), (290, 85), (152, 200), (204, 204)],
]


def isolate(image, offset):
    # Match the common shell and feet in all three crops, before removing the backdrop.
    matrix = np.float32([[0.75, 0, -330.0 - offset], [0, 0.75, -202.5]])
    rgb = cv2.warpAffine(image, matrix, (SOURCE_WIDTH, SOURCE_HEIGHT), flags=cv2.INTER_CUBIC)
    b, g, r = cv2.split(rgb.astype(np.int16))
    score = (g - b) + (g - r)
    probable = (score > 3) & (g < 247) & (b < 215)
    safe = cv2.erode(probable.astype('uint8'), np.ones((7, 7), np.uint8))
    hull = cv2.dilate(probable.astype('uint8'), np.ones((17, 17), np.uint8))
    labels = np.full(rgb.shape[:2], cv2.GC_BGD, np.uint8)
    labels[hull != 0] = cv2.GC_PR_BGD
    labels[probable] = cv2.GC_PR_FGD
    labels[safe != 0] = cv2.GC_FGD
    cv2.grabCut(rgb, labels, None, np.zeros((1, 65)), np.zeros((1, 65)), 5, cv2.GC_INIT_WITH_MASK)
    mask = np.uint8((labels == cv2.GC_FGD) | (labels == cv2.GC_PR_FGD))
    _, components, stats, _ = cv2.connectedComponentsWithStats(mask)
    mask = np.uint8(components == 1 + stats[1:, cv2.CC_STAT_AREA].argmax())
    contours, _ = cv2.findContours(mask, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    cv2.drawContours(mask, contours, -1, 1, cv2.FILLED)
    alpha = cv2.GaussianBlur(mask.astype(np.float32), (5, 5), 0.7)
    return np.dstack((rgb.astype(np.float32) * alpha[..., None], alpha * 255.0))


def coordinates(source, target, triangles):
    """Map each output triangle to the corresponding area in a reference pose."""
    ys, xs = np.mgrid[:SOURCE_HEIGHT, :SOURCE_WIDTH]
    mapped_x = xs.astype(np.float32)
    mapped_y = ys.astype(np.float32)
    for tri in triangles:
        destination = target[tri].astype(np.float32)
        left, top, w, h = cv2.boundingRect(destination)
        local = np.zeros((h, w), np.uint8)
        cv2.fillConvexPoly(local, np.round((destination - (left, top)) * 256).astype(np.int32), 1, shift=8)
        y, x = np.where(local)
        x, y = x + left, y + top
        affine = cv2.getAffineTransform(destination, source[tri].astype(np.float32))
        mapped_x[y, x] = affine[0, 0]*x + affine[0, 1]*y + affine[0, 2]
        mapped_y[y, x] = affine[1, 0]*x + affine[1, 1]*y + affine[1, 2]
    return mapped_x, mapped_y


def refine(warped, amount):
    # The landmark mesh moves the head over large distances. A local flow pass
    # aligns the remaining contours before blending the two source textures.
    images = [
        cv2.cvtColor(np.uint8(np.clip(p[:, :, :3] + 248 * (1 - p[:, :, 3:] / 255), 0, 255)),
                     cv2.COLOR_BGR2GRAY)
        for p in warped
    ]
    flow = cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
    y, x = np.mgrid[:SOURCE_HEIGHT, :SOURCE_WIDTH]
    grid = np.float32(np.dstack((x, y)))
    return [
        cv2.remap(warped[i], grid - ratio * flow.calc(images[i], images[1-i], None),
                  None, cv2.INTER_LINEAR)
        for i, ratio in enumerate((amount, 1 - amount))
    ]


def frame(sprites, landmarks, position):
    middle = 5 / 12
    segment, amount = ((0, position / middle) if position < middle
                       else (1, (position - middle) / (1 - middle)))
    if amount in (0, 1):
        mixed = sprites[segment + int(amount)].copy()
    else:
        a, b = landmarks[segment:segment + 2]
        middle = (1 - amount) * a + amount * b
        triangles = Delaunay(middle).simplices
        warped = [
            cv2.remap(pose, *coordinates(original, middle, triangles), cv2.INTER_LINEAR)
            for pose, original in zip(sprites[segment:segment + 2], (a, b))
        ]
        aligned = refine(warped, amount)
        mixed = (1 - amount) * aligned[0] + amount * aligned[1]
    # Keep the unobstructed shell and front foot anchored to the idle reference.
    y, x = np.mgrid[:SOURCE_HEIGHT, :SOURCE_WIDTH]
    shell = np.clip((128 - x) / 18, 0, 1)
    feet = np.clip((y - 251) / 8, 0, 1) * np.clip((299 - x) / 12, 0, 1)
    anchored = np.maximum(shell, feet)[..., None]
    mixed = mixed * (1 - anchored) + sprites[0] * anchored
    scale = min(WIDTH / SOURCE_WIDTH, HEIGHT / SOURCE_HEIGHT)
    scaled_width = round(SOURCE_WIDTH * scale)
    scaled_height = round(SOURCE_HEIGHT * scale)
    result = np.zeros((HEIGHT, WIDTH, 4), np.uint8)
    x, y = (WIDTH - scaled_width) // 2, (HEIGHT - scaled_height) // 2
    result[y:y + scaled_height, x:x + scaled_width] = np.rint(
        cv2.resize(mixed, (scaled_width, scaled_height), interpolation=cv2.INTER_AREA)
    ).clip(0, 255).astype(np.uint8)
    return result


def main():
    image = cv2.imread(sys.argv[1], cv2.IMREAD_COLOR)
    if image is None or image.shape != (887, 1774, 3):
        raise ValueError('Expected the 1774×887 shared reference')
    cv2.setNumThreads(1)
    cv2.setRNGSeed(0)
    sprites = [isolate(image, offset) for offset in (0, 324, 652)]
    landmarks = np.float32([FIXED + points for points in MOVING])
    frames = [frame(sprites, landmarks, i / (FRAMES - 1)) for i in range(FRAMES)]
    output = Path(__file__).resolve().parents[1] / 'ime/src/turtle/sprites/turtle.bgra.zlib'
    output.write_bytes(zlib.compress(b''.join(pixels.tobytes() for pixels in frames), 9))
    if len(sys.argv) > 2:
        preview = np.concatenate([frames[i] for i in (0, 7, 15, 25, 36)], axis=1).astype(np.float32)
        rgb = preview[:, :, :3] + (1 - preview[:, :, 3:] / 255) * [245, 250, 254]
        cv2.imwrite(sys.argv[2], np.rint(rgb).clip(0, 255).astype(np.uint8))


if __name__ == '__main__':
    main()
