#pragma once
#import <Foundation/Foundation.h>
#import <Security/Security.h>
#import <CommonCrypto/CommonDigest.h>

#define RT_UPDATER @"/Library/Application Support/Rustype/"
#define RT_PAUSE RT_UPDATER @"PauseUpdates"

static NSString *const source=@"https://github.com/poopsterbate/Rustype/releases/latest/download/";
static NSData *SignedRelease(NSData *manifest,NSString **version,NSUInteger *length) {
    if(!manifest || manifest.length>1024)return nil;
    NSString *s=[[NSString alloc]initWithData:manifest encoding:NSASCIIStringEncoding];
    NSArray<NSString *> *lines=[s componentsSeparatedByString:@"\n"];
    if(lines.count!=6 || ![lines[0] isEqual:@"Rustype-Mac-1"] || lines.lastObject.length ||
       lines[3].length!=64 || lines[4].length!=512 || lines[2].integerValue<1 || lines[2].integerValue>150000000)return nil;
    NSData *signedText=[[s substringToIndex:s.length-lines[4].length-1] dataUsingEncoding:NSASCIIStringEncoding];
    NSData *signature=[[NSData alloc]initWithBase64EncodedString:lines[4] options:0];
#ifdef RT_BACKGROUND
    NSData *publicKey=[NSData dataWithContentsOfFile:RT_UPDATER @"publisher.der"];
#else
    NSData *publicKey=[NSData dataWithContentsOfFile:[NSBundle.mainBundle pathForResource:@"publisher" ofType:@"der"]];
#endif
    if(!publicKey || !signature)return nil;
    NSDictionary *params=@{(__bridge id)kSecAttrKeyType:(__bridge id)kSecAttrKeyTypeRSA,
                           (__bridge id)kSecAttrKeyClass:(__bridge id)kSecAttrKeyClassPublic};
    SecKeyRef key=SecKeyCreateWithData((__bridge CFDataRef)publicKey,(__bridge CFDictionaryRef)params,NULL);
    if(!key)return nil;
    BOOL ok=SecKeyVerifySignature(key,kSecKeyAlgorithmRSASignatureMessagePKCS1v15SHA256,
                                (__bridge CFDataRef)signedText,(__bridge CFDataRef)signature,NULL);
    CFRelease(key);
    if(!ok)return nil;
    *version=lines[1];*length=lines[2].integerValue;
    return [lines[3] dataUsingEncoding:NSASCIIStringEncoding];
}
static BOOL ValidPackage(NSURL *file,NSData *expected,NSUInteger length){
    NSData *mapped=[NSData dataWithContentsOfURL:file options:NSDataReadingMappedIfSafe error:nil];
    if(!mapped || mapped.length!=length)return NO;
    unsigned char digest[CC_SHA256_DIGEST_LENGTH];
    CC_SHA256(mapped.bytes,(CC_LONG)length,digest);
    NSMutableString *hex=[NSMutableString string];
    for(int i=0;i<CC_SHA256_DIGEST_LENGTH;i++)[hex appendFormat:@"%02X",digest[i]];
    return [[hex dataUsingEncoding:NSASCIIStringEncoding] isEqual:expected];
}
