#import <Cocoa/Cocoa.h>
int main(int argc,const char **argv) {
    @autoreleasepool {
        NSBitmapImageRep *image=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:36 pixelsHigh:36 bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
        [NSGraphicsContext setCurrentContext:[NSGraphicsContext graphicsContextWithBitmapImageRep:image]];
        [[NSColor blackColor] setStroke];
        NSBezierPath *p=[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(4,12,28,14) xRadius:2 yRadius:2];
        p.lineWidth=3;
        [p moveToPoint:NSMakePoint(18,2)];[p lineToPoint:NSMakePoint(18,34)];[p stroke];
        image.size=NSMakeSize(18,18);
        return [image.TIFFRepresentation writeToFile:@(argv[1]) atomically:YES]?0:1;
    }
}
