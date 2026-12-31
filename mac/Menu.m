#import <Cocoa/Cocoa.h>

// Render the same brush strokes as the Windows icon at native resolution.
static NSBitmapImageRep *draw(NSArray<NSArray<NSString *> *> *strokes, int size, BOOL menu) {
    NSBitmapImageRep *image=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:size pixelsHigh:size
        bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    [NSGraphicsContext saveGraphicsState];
    [NSGraphicsContext setCurrentContext:[NSGraphicsContext graphicsContextWithBitmapImageRep:image]];
    NSAffineTransform *transform=[NSAffineTransform transform];
    [transform translateXBy:0 yBy:size];[transform scaleXBy:size/64.0 yBy:-size/64.0];[transform concat];
    if(!menu){
        [[NSColor colorWithSRGBRed:27./255 green:28./255 blue:32./255 alpha:1] setFill];
        [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(0,0,64,64) xRadius:14 yRadius:14] fill];
    }
    for(NSArray<NSString *> *coords in strokes) {
        NSBezierPath *path=[NSBezierPath bezierPath];
        [path moveToPoint:NSMakePoint(coords[0].doubleValue,coords[1].doubleValue)];
        for(NSUInteger i=2;i<coords.count;i+=6) {
            [path curveToPoint:NSMakePoint(coords[i+4].doubleValue,coords[i+5].doubleValue)
                 controlPoint1:NSMakePoint(coords[i].doubleValue,coords[i+1].doubleValue)
                 controlPoint2:NSMakePoint(coords[i+2].doubleValue,coords[i+3].doubleValue)];
        }
        [path closePath];
        NSColor *ink=menu?NSColor.blackColor:NSColor.whiteColor;
        if(!menu && coords==strokes.lastObject)
            ink=[NSColor colorWithSRGBRed:1 green:69./255 blue:76./255 alpha:1];
        [ink setFill];[path fill];
    }
    [NSGraphicsContext restoreGraphicsState];
    return image;
}

int main(int argc,const char **argv) {
    @autoreleasepool {
        if(argc!=3)return 1;
        NSString *text=[NSString stringWithContentsOfFile:@"scripts/mark.txt" encoding:NSUTF8StringEncoding error:nil];
        NSMutableArray *strokes=[NSMutableArray array];
        for(NSString *line in [text componentsSeparatedByCharactersInSet:NSCharacterSet.newlineCharacterSet]){
            if(!line.length || [line hasPrefix:@"#"])continue;
            NSArray *coords=[line componentsSeparatedByString:@" "];
            if(coords.count<8 || (coords.count-2)%6)return 1;
            [strokes addObject:coords];
        }
        if(!strokes.count)return 1;
        NSBitmapImageRep *menu=draw(strokes,36,YES);
        menu.size=NSMakeSize(18,18);
        if(![menu.TIFFRepresentation writeToFile:@(argv[1]) atomically:YES])return 1;
        NSData *icon=[draw(strokes,1024,NO) representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        return [icon writeToFile:@(argv[2]) atomically:YES]?0:1;
    }
}
