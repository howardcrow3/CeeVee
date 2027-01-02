// Mac App Store purchase, for the `mas` build only (see docs/APP_STORE.md).
// StoreKit 1 on purpose (Apple marks it deprecated in macOS 15 but it still works and is still accepted in review;
// StoreKit 2 is Swift-only and would need a Swift toolchain in the build): it is plain Objective-C, so it links from Rust through a few C functions, and it
// handles a non-consumable purchase, restore and Ask to Buy the same as StoreKit 2.
#import <Foundation/Foundation.h>
#import <StoreKit/StoreKit.h>

// event: 1 owned (bought or restored), 2 restore finished with nothing to restore, 3 failed (message), 4 cancelled,
//        5 the product is not available (not set up in App Store Connect yet, or no network)
typedef void (*ceevee_store_cb)(int event, const char *message);

static ceevee_store_cb g_cb = NULL;
static NSString *g_product = nil;
static BOOL g_owned_seen = NO;

@interface CeeveeStore : NSObject <SKPaymentTransactionObserver, SKProductsRequestDelegate>
@property(nonatomic, strong) SKProductsRequest *request;
@end

static CeeveeStore *g_store = nil;

static void emit(int event, NSString *message) {
    if (g_cb) g_cb(event, message ? [message UTF8String] : "");
}

@implementation CeeveeStore

- (void)paymentQueue:(SKPaymentQueue *)queue updatedTransactions:(NSArray<SKPaymentTransaction *> *)transactions {
    for (SKPaymentTransaction *t in transactions) {
        switch (t.transactionState) {
            case SKPaymentTransactionStatePurchased:
            case SKPaymentTransactionStateRestored:
                if ([t.payment.productIdentifier isEqualToString:g_product]) {
                    g_owned_seen = YES;
                    emit(1, @"");
                }
                [queue finishTransaction:t];
                break;
            case SKPaymentTransactionStateFailed:
                if (t.error.code == SKErrorPaymentCancelled) emit(4, @"");
                else emit(3, t.error.localizedDescription);
                [queue finishTransaction:t];
                break;
            default:
                break; // purchasing or deferred (Ask to Buy): wait for the next update
        }
    }
}

- (void)paymentQueueRestoreCompletedTransactionsFinished:(SKPaymentQueue *)queue {
    if (!g_owned_seen) emit(2, @"");
}

- (void)paymentQueue:(SKPaymentQueue *)queue restoreCompletedTransactionsFailedWithError:(NSError *)error {
    if (error.code == SKErrorPaymentCancelled) emit(4, @"");
    else emit(3, error.localizedDescription);
}

- (void)productsRequest:(SKProductsRequest *)request didReceiveResponse:(SKProductsResponse *)response {
    SKProduct *p = response.products.firstObject;
    if (!p) { emit(5, @""); return; }
    [[SKPaymentQueue defaultQueue] addPayment:[SKPayment paymentWithProduct:p]];
}

- (void)request:(SKRequest *)request didFailWithError:(NSError *)error {
    emit(3, error.localizedDescription);
}

@end

// Start listening. Must run at launch so a purchase that finished while the app was closed is delivered.
void ceevee_store_start(const char *product_id, ceevee_store_cb cb) {
    @autoreleasepool {
        g_cb = cb;
        g_product = [NSString stringWithUTF8String:product_id];
        g_store = [CeeveeStore new];
        [[SKPaymentQueue defaultQueue] addTransactionObserver:g_store];
    }
}

void ceevee_store_buy(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (![SKPaymentQueue canMakePayments]) { emit(3, @"Purchases are turned off on this Mac (Screen Time or a device restriction)."); return; }
        g_store.request = [[SKProductsRequest alloc] initWithProductIdentifiers:[NSSet setWithObject:g_product]];
        g_store.request.delegate = g_store;
        [g_store.request start];
    });
}

void ceevee_store_restore(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        g_owned_seen = NO;
        [[SKPaymentQueue defaultQueue] restoreCompletedTransactions];
    });
}

// Quiet check at launch, with no sign-in prompt: does the app receipt on disk name the product?
// The receipt is signed by Apple; this only looks for the product id in it, which is enough to show the unlock and
// lets a later restore confirm it. Returns 1 when found.
int ceevee_store_receipt_has_product(const char *product_id) {
    @autoreleasepool {
        NSURL *url = [[NSBundle mainBundle] appStoreReceiptURL];
        NSData *data = url ? [NSData dataWithContentsOfURL:url] : nil;
        if (!data) return 0;
        NSData *needle = [[NSString stringWithUTF8String:product_id] dataUsingEncoding:NSUTF8StringEncoding];
        return [data rangeOfData:needle options:0 range:NSMakeRange(0, data.length)].location != NSNotFound ? 1 : 0;
    }
}
