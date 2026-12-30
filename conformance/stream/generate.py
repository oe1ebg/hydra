#!/usr/bin/env python3
"""Make the synthetic packed-stream test files and their MANIFEST (capability codeplug-read).

Only the Python standard library is used, and nothing of the pack's code. The output is always the same.

A stream has a 13-byte header: the properties byte 0x5D, the dictionary size (32 bits, little-endian), the unpacked
size (32 bits) at offset 5 and the stream length (32 bits) at offset 9, then the range coder bytes. The first body
byte is 0.

Streams without an end marker come from this script's own small encoder. The encoder codes a list of operations
(literal, match, short repeat, repeat 0 to 3), so a stream can hold every symbol type. Each stream of the own encoder
is decoded again with the standard library (module lzma) and compared with its image. Streams with an end marker are
fixed inputs (STDLIB_FIXED, made once with the standard library): another version of the library can compress to
other bytes. They are written as they are, and the script checks that the standard library decodes them to the image.

    python3 conformance/stream/generate.py [OUTPUT_DIRECTORY]   default: the directory of this script
    python3 conformance/stream/generate.py --big OUTPUT_DIRECTORY
        writes big.stream and big.image of about 4.5 MB (the test run makes them; they are not committed)
"""
import hashlib
import json
import lzma
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
BASE_IMAGE = os.path.join(HERE, '..', 'directory', 'show_tables_escape.sample')
MODEL_AT, MODEL_LEN = 0x3C, 28

# Streams with an end marker, made once with lzma.compress(format=FORMAT_ALONE) from the image `image_a` and patched
# to the header above. Fixed input.
STDLIB_FIXED = {
    'image_a_stdlib': (
        '5d000001007f120000c8110000000b004bf7c13f961010d179368ccc933a4da17b8e86841659647f4898e6eaf5100a89'
        'e9e06a8f3a57648cc1cbce10c34f83b3ad98c74f81e2452c3b347ab0c69c9a7d1950854388343a136d69543686ddc45f'
        '34495054830213aa266558faba9562797b8acd98659ef59d2181c2874d61b125b6b6f60914503ab470a0acc2f92946ad'
        '9ae529df21d8b8df5956631afc82e27622b2d414775b7f3b96250fbc5f2e6601bf60bc85d5f7546c570c355699f77b68'
        '9d1fc9658b42cc48ebdca694e71665cf44f01ef4b6b6a1864e5912e19da3e6fcea90911d96ae17b0762cdea546bed22f'
        'bbbd82f9a2afa611fcad35d0a257a9a3f3d9510626208956eb59ba353aa8b53137f04e3f60c199c3eb16fa745c61a836'
        '484e758ab0ce8f6b72b8f777864354a9ded3d5567d3ce75a4482f78830b64d4e0a1929c1bc24363327be5564262ac94a'
        'a4970517942131bcae62836466a0945c24dcaf1a2263f8530367d4da5a46a41391bc7c5686166c063bff4daaa31adbd7'
        'b45aafb50d541fcae86d76af83c3028e6c47b225b2a2b72169ef90f7a07ef2e1f61a38837e5bee43a62631ccfa48f096'
        '682e32be57f0ed9a85665895d7b1fe95e1cee7dae392b9ae423eba4122ab440b910de38baa0e122680c0da7b34655527'
        '80b5cd111f8c456103c9c42bde159b6cefb47279edc85927ccdbe4e16fcbab0a19368e9de49537379260a7f353ee62c6'
        'bbc9e7a450b11e1fa2d6650f54010ca471943a5f2100e047323cfdfe22aa952c611a68d41faf7cc68685e8b81c68b5e3'
        '0fb2f5b0fe6d80f363b634d8664101ae26573b235be0d8660e93f291fd382044dd12619128dc6b7401f519c45e38536d'
        'c243963a3c0b42fa77999d4843e3c380ad0266fd5269926045830a430c6cf37af2dfdda3d83b6e14c052f5997937c373'
        '4126045425654c23104a3b95b445195579614360b8c415c09553dbd6ffc6365525247299d125ea6a0d448611c329933d'
        '6e0f7bdcca49919a4b757978e672e88d85bc85558ae09a318aada853d480512a141c7f9595ab5ca846c4b61f08b54071'
        '2f68e1780810acf93d864455ecef97533ba5e04aaad36e491cc25b099497f643defba00cfbd0db6b38c9140438637ade'
        '33a6f702ea080ffe8908648f7979434cd58a684b441ac5b26fb2b6eb4e4aaac622a6ecdaa629c2527553a36e65b35a19'
        '3352b821d4603db9ec0bf4e26e9035662f1f72c9897cdc40f906cdefc0a06c25e7cbfd00dd6a66373fa6abaeaad857c9'
        '686346f183775350f31becd33885f4615d5e08737b62b7fd160e6c234f0fcaf1531413444ad757ad778372894b97d20e'
        '34aefb6d89611750f1b4a81305115522cc26a86011e6b5eb3925b85fb2dc5f2c7e7be150251cd5698c2d26f7e9712d4f'
        '57465e5748a0af5b8a331e9011cbae9a4c3dfd4c535101be93e5cf64967c1388c36a7d937daa5c835f7b7598dae7f63d'
        'ace5124da41b535b71c0c84f8e424538e3be8e8bdb3c460d24612c7c06e37718cbeac7d45821e000b3400200b754aad5'
        'a0aec67910a3f112f597259d041ba1e017bf9d576e20e6bba9be70d77130f85cfc2612193ef88d868f9c8733c0aefcba'
        'fc5c49dde40f3531c58461471b74b682705b565d99c6348e28d4997d640622e9b6809f1b6cd4908add52bc958feb160d'
        'fb2c13a7d02c5a70c7ae305ee36ce391ff9c224382568df55e202cb83f31e140df7f6b955d264e9c2086b515634343f5'
        '1b3a0de1f4651906b103343cdbb05bd5b6119c4ae97e7c641093bc0c4858b32f2f47d1c7b6b368c44999d206a5b5e3c2'
        'd11b082e64200a250d6aa7581e25bdd08bf88e4f67af4887f50c578d48f297016883f793069c45ebe072f70178d4861a'
        '61e4347bcdfa52f60a02f50698f5af792217b3847bb8dfbce4d30a75c4afcbd4e8b7be37bf14710e4c1d1e8e34ff4908'
        '06d702327125d6de53036744a4e9527b7b4dee842d5b7f752789c9dfadd3a0dba86da8879864d947e6424d7dbff62fd7'
        'edced509e1f1776a1c0565b7445968c312a842ef62076040b22d4643e4a4d13b0bb86ee1e5eacc5d422c12570ff176a4'
        '0b1f946122814e190e8c49af141dabe70ba3b52b50284ebcfa37d21c697a604a77c174368e8b4ee1f2c32448dc6a8552'
        '21f1e34f965126400efedf5cc7e33f40987449cecb2a21b1cc70937d7de5dda0ebeafe91e2c0704686abef35b6345bd7'
        '52447cef3add75972683707037efe47f13697a0f8a22260e97e4eece4c92090e1ca1656d627ca67257b3c06957f8580a'
        '6cf1e78d68077859938468bf5fb2a50d5b279e387f829e174b57dc00024218d468b009ec5dc6bb420271cba9cdbddc50'
        '9629156ab7fc98f7351b52891799b7072bf95f0b2757eb13bf330ccf55eab3d759db5304e07fda7594cae568b331ed6b'
        'dfefac83468aa39d2307dae4fc50d787faaaa732e5eab7f2353262c0da0da1d0267e296995370e15f09633c8ba163088'
        '701659b224552507a111bc238f2e533f346f8224f6ed527685608aecee06e7e5c48f9d2ac96d70925359f53f563dcf81'
        '91f61301ec7ed41738af1713ea04f0f8e8b2093d2833fdbe041f2c9cc385c459c3f926deeb7ba4e38b8b897f89151b23'
        'a89e5cd17821d5e985af3f3e2dd98d75a7e4151f76bcad4e5ed42d74e635d57f871a1f9b2b02ef32c712543409392112'
        'e0eafd30e5d06957b8c25cf8914a4ed11deee63a653f96a259fd8a874de739256dd5a7c70609f41458f931d5d3e4b963'
        '46db9e7ce381975792794d618c9c53d4341f7cedf34f73de3189bb3ed481d811e088a96a8255d7b33b049877b390b7cd'
        '95b471eca9106d89c00007ce9621e5657a9dd7ea1d9ea8bb1f15777fda203af1c8988a9d07c7345183ab20828e565ec9'
        '203355f72d07ea30b59a0a181f17bfac8ec4439f5828617c564a2100f7d830c1d7cb7c996d996c5830964ff3eaafc91a'
        '04d6d23364012f9704f9aa5c4bbc912b1715baca3aefa91d947420dc9c8918a5248f5b2a3a4207726ff07a5c2f4d8368'
        '914e05e4f096843a75a7be7f4c7d7048c4e7c96233c634fe210b1acc224b884128cf4491fb3103854e8a2905ad310a05'
        'fb37c67c510292d91b1a9381d0b430fcbd9896a11e95116c3c1feacf684fe25a797ee8fdd3b6dca794e25662cb5b91bc'
        '8242e03616c6df0465be2bfc070e1fe272b44c479e4f8b795725e43f5227017752b73a9bb8f79ce49bad6cdbd202f544'
        '086244ba1cfa55aab8b6c16e13e9c1330ecbc31eaadc2dd3c16136db68be47e6657d5d6c8d604c9e369cb83ee6f78223'
        'ae1d7b7b7f668b461ba48602f2820fbeaa55443eb70265a974c2767c894271c8bb05bfdd729f49da30605536865bfa7e'
        'a64dc91014502aade14f1cbb7b6acf79c6232bfdc083a000d0fe526de33bfc4c9825ce13f48bee6928a2a893cc4829d2'
        '5e1fbbcfff7e4991cb599e70c93fa323fc5f576deaf1672b84ebc01d5c89c1cb74c0e10373b3596920a712e0a2b204a5'
        '3b64178164fa2d5cc2e4ba2d445a535c6fa8bee85732dcc92bb2b72623fa4457f2f0b3ce931236e451c3f91fa6f064b8'
        'c1fdb8ed5e32d98f836c125265b3fcfb21c3c55ff56f161fb49eb6b2f29ec686debeb58cf055ae60fbbaafaa2b838486'
        '969abd84c40511a18a8d119165c3be71f52dc26ca827c3cfbe1e72ff0d93fe7c087f1f802cc49c9d4fcceb8cf62db153'
        'e785f69cb35e8511f8e5345ad882d3fa0a15ce92736801e18db09b7cb4ba544d3d9114dfcc8a11bcfe1e2a47eecb525f'
        '25abf74c1f503e1738f27834abab8edf2a2a9bc7fbee7172404caa93e4b693ca99f49b329e49309fe2bdf372b779dd32'
        '37f429ef6ab2385b21795f497286bac76d648609b977c4287fbefb2299501f76e080beea62b179091da82b694f2c51df'
        'cecccf2ff967f3853727f5a44ce4f45a75da8020e5113ae02192024382b48d49d88ab1590b3edb27fc7801049b9e362d'
        'd09c2162f56da268d6ffb01a2189c09cb261bca4d992e630609514bdd7a0bdb2ee45ac5fd6a43f3ad489db7b8d6775df'
        '7d3c436d04c2fb64279abb287fed1ddac7e1481fa96a5fb496210b7119787bbcfb4caa752aae1834c8c60fe8cc6a3a88'
        '0f14a93f3ce4ae46453abe86064a66f1297a8ecc185118be37e31ef14575407ffdaa1a6ae86892d172445aede8024814'
        'b7cec8f78c1d7e1264075cb4963251ecab5ec8d0d0072be3fad117f3197e8a4d7fba7b762fffdcebd62589df4a4a270e'
        'e8088af7f6c046f1ee7c87d4a8eefba69ee264eb4625170cabf1f1bb9ee48342726d755b97043118ad7a73ddef9321dd'
        '1c71f062cd0c28dcde40f0406e76fe2bf40829e4f85f6292341852910dbd60bdb2792fb3ff0fa42a8dbba7f774e4cb54'
        'a5cb07b26e95c412389c6e0e0e679d2ba4440bfe7e966fc3c70a32cca1b06bd23e961a3d08b5d1630717624afe66ebac'
        '24ec40e81db8e6fb1c9ce7cf66add1bebbdf4828e59f060969c1c9ae30b9e185f20f795e182af8a60a8fdc638af38645'
        '14c54b7f28c044f57df6c3c6818cbc9e0d3e24b81b7a8f2a3427969dabcd3d4a18bcc38c7e67eb01174678979251399c'
        '8bf996f5185783fbea053d5012e7199665202f27ad7c3b2d246e702f1a7a90f110db6321aa8121a4d8bfa06d7c4b10ba'
        '17eca85f02238d646a2587335d26f2174ee22fff3426053228b347d5fecdcbb472a39a57162072096cfe0f9ae18a7305'
        'a3c96e89de5ad8401ef2618c3b83ee4909d99fadc990fd907c2d3939f9f38fe5662e66c88e1b175b3ac3db38720f7afa'
        '021fc0d5219b24437d43a00cc7601732180dab49a78805708d95a1f2407b42f0a1a8d7aa3b45503e6307681df215aca2'
        '066e6c60b59decacbba6690cd62947d442a859022fa8a89b46158e9cb35128d7b0c81ca9e7d5b1f83a4ecb5feb9883d0'
        '709719bec6120be77c20bac92f5f8c9d2bff387aab55624298a541cbf5df14fe08abbcfbd81d3996bf7027c11866b6ae'
        'fd09af885fca0b47df419b043d71593e6e230a420a67d0c6639a60dc23f94ae5aa70ba5db995f364c3c4f1f6438554e8'
        '563e4ffccc418eaa10f5be17b856874075dd362443370f3be3f69981743698c7917d6e41f0733fce14de20968a8d0649'
        'd45ef04a067d0518a7788efa648a709771a8970b30432891e9cd113716f6f73ab019385805002f3f40de82dd4bfa5bbe'
        '3ccc5d78b955ac794bab3b726b0b2e506735ecf14a3ac589fb183b1d77ad460ae27a44c58ebf535786cb50d2d0fdb1e0'
        'f06f2db3ceafc5f7808a06e3b242232b1048883cffa817a91efb8894170825b1c96c1a10469c01dc0d709ae3f85190f0'
        'b854f1d1ce716e751381f3bce40a6570adce96c4e98ae4ef87a17b692d6e60024c4d2e0dd7f7ebe3a738b551aef71673'
        'bc93aa70b275f559d6cf8fcf41e2734ab41b5769a04ebd17f6d96f5e8c5d8e2a39a344f47efae609518d1442d8483c7c'
        '2adc3d4e839fc491488c1eae4a66be5d1056dc587855c8b570d9f761e3035fd6ecd0b494c9f40727dfd169679f7825b8'
        '7158f99fe8f53e44c44b765364d7bede9537b4101dcca62cf3417775999c3fd232c244bdaf06644968e6beb69c85a99e'
        '1c37d9c192202e5878da6d8d30771c21334f36ef19f5db714f7749b1d6f8017604594de65e01cb8db43c7f06deba5184'
        '4d1c86ea81c3dae4100f156234528a0806028f6555013350a2d59f5dc28eaabbe62378a7820eb105dd0cc8e6e31a8fa6'
        'aa3a01fb309f8fdd3d3616d18dbfa2ada90a91b435675f065aa58d62b167b4bc7299d40409374d63a35bae118ff8ac79'
        'cd0904b84af110a6388372fefc1f084f7482f88ba0aa14f9795abdb27423f63b8a5bfb20c990d7634ad38be15a2dc203'
        '6b5e9f701ed42147a8bd7ca96697a7e4b231312f4f6040c787bb1f8d64832d1afd33db394aa6e1505dff4581910c13e2'
        'b0f272e5ee08e6f341143be864f1f61b5d1c0a9bc9a98503aeeb822c5f84f1ca5be3080438f3d905e58e234940edf4ae'
        'd34c9235cef816a931c29020d4a7b5262bbcdf6ab076fd4a98b0ea4de92c3bb08c574912c7b5eb448e5c6eb37a894531'
        '1bb0c87dffbfdf95eed8c079c2b913e31a0158887ef6af487a45178d7f6f8d4335decf5dd026437a696bdf17e9d37aba'
        '0af41539650289b11bfe86b616d1d2ce3fd14879aaa582e155de5801ef116673ed03a6141c1c0416947e0bb9a3cd59bf'
        '9ce79d78494996b49582f1cc02b4a73270bb48321b2ce71a6102a9f24728e7d4c89662fa198142f51610e19c749388f0'
        '0928627f392b666ba3c51c7cb1412a39cc7b096e7833616372c63d262a2c21370dde4522ad2131006f47f23e9dabbd6d'
        '5ab30143d88176fb0c35722c87d4a7eb13999cb27c28af85808e8c082c20a5f78b236ffdf63b6d4f'
    ),
}

LISTED_MODEL = b'HP785-000G0000-MB00DC-Uv-0-G'   # 28 bytes: no zero byte in the model string
LISTED_MODEL_2 = b'HM785-000G000D-0B00DC-Uv-H-K'   # 28 bytes: the second listed model
UNLISTED_MODEL = b'HP785-SYN-A'
PLANT_SERIAL = b'PLANTED-SERIAL-0042'
PLANT_KEY = bytes.fromhex('c15a7e90b3d2f4a6e8091b2c3d4e5f60')


# ---- a small range coder and LZMA encoder: lc 3, lp 0, pb 2 -------------------------------------------------------


class Encoder:
    def __init__(self, marker=False):
        self.low, self.range, self.cache, self.cache_size = 0, 0xFFFFFFFF, 0, 1
        self.out = bytearray()
        self.data = bytearray()
        self.state = 0
        self.reps = [0, 0, 0, 0]
        self.marker = marker
        init = lambda n: [1024] * n
        self.is_match = [init(4) for _ in range(12)]
        self.is_rep, self.g0, self.g1, self.g2 = init(12), init(12), init(12), init(12)
        self.rep0_long = [init(4) for _ in range(12)]
        self.literal = init(0x300 * 8)
        self.pos_slot = [init(64) for _ in range(4)]
        self.special = init(115)
        self.align = init(16)
        self.len_coders = [self._len_coder(), self._len_coder()]

    @staticmethod
    def _len_coder():
        init = lambda n: [1024] * n
        return {'choice': init(2), 'low': [init(8) for _ in range(4)], 'mid': [init(8) for _ in range(4)],
                'high': init(256)}

    # range coder
    def _shift_low(self):
        if self.low < 0xFF000000 or self.low >= (1 << 32):
            carry = self.low >> 32
            temp = self.cache
            while True:
                self.out.append((temp + carry) & 0xFF)
                temp = 0xFF
                self.cache_size -= 1
                if self.cache_size == 0:
                    break
            self.cache = (self.low >> 24) & 0xFF
        self.cache_size += 1
        self.low = (self.low & 0x00FFFFFF) << 8

    def _bit(self, probs, i, bit):
        p = probs[i]
        bound = (self.range >> 11) * p
        if bit == 0:
            self.range = bound
            probs[i] = p + ((2048 - p) >> 5)
        else:
            self.low += bound
            self.range -= bound
            probs[i] = p - (p >> 5)
        while self.range < (1 << 24):
            self.range = (self.range << 8) & 0xFFFFFFFF
            self._shift_low()

    def _direct(self, value, count):
        for i in reversed(range(count)):
            self.range >>= 1
            if (value >> i) & 1:
                self.low += self.range
            while self.range < (1 << 24):
                self.range = (self.range << 8) & 0xFFFFFFFF
                self._shift_low()

    def _tree(self, probs, count, value):
        m = 1
        for i in reversed(range(count)):
            b = (value >> i) & 1
            self._bit(probs, m, b)
            m = (m << 1) | b

    def _reverse_tree(self, probs, base, count, value):
        m = 1
        for _ in range(count):
            b = value & 1
            value >>= 1
            self._bit(probs, base + m - 1, b)
            m = (m << 1) | b

    # symbols
    def _length(self, coder, pos_state, length):
        l = length - 2
        if l < 8:
            self._bit(coder['choice'], 0, 0)
            self._tree(coder['low'][pos_state], 3, l)
        elif l < 16:
            self._bit(coder['choice'], 0, 1)
            self._bit(coder['choice'], 1, 0)
            self._tree(coder['mid'][pos_state], 3, l - 8)
        else:
            self._bit(coder['choice'], 0, 1)
            self._bit(coder['choice'], 1, 1)
            self._tree(coder['high'], 8, l - 16)

    def _distance(self, dist0, length):
        if dist0 < 4:
            slot = dist0
        else:
            n = dist0.bit_length() - 1
            slot = 2 * n + ((dist0 >> (n - 1)) & 1)
        self._tree(self.pos_slot[min(length - 2, 3)], 6, slot)
        if slot >= 4:
            footer = (slot >> 1) - 1
            base = (2 | (slot & 1)) << footer
            reduced = dist0 - base
            if slot < 14:
                self._reverse_tree(self.special, base - slot, footer, reduced)
            else:
                self._direct(reduced >> 4, footer - 4)
                self._reverse_tree(self.align, 0, 4, reduced & 15)

    def _copy(self, dist0, length):
        assert 0 <= dist0 < len(self.data), 'distance reaches before the output'
        for _ in range(length):
            self.data.append(self.data[-dist0 - 1])

    def literal_op(self, byte):
        pos_state = len(self.data) & 3
        self._bit_at(self.is_match[self.state], pos_state, 0)
        prev = self.data[-1] if self.data else 0
        base = 0x300 * (prev >> 5)
        symbol, matching = 1, self.state >= 7
        match_byte = self.data[-self.reps[0] - 1] if matching else 0
        for i in reversed(range(8)):
            bit = (byte >> i) & 1
            if matching:
                mbit = (match_byte >> i) & 1
                self._bit(self.literal, base + ((1 + mbit) << 8) + symbol, bit)
                matching = mbit == bit
            else:
                self._bit(self.literal, base + symbol, bit)
            symbol = (symbol << 1) | bit
        self.data.append(byte)
        self.state = 0 if self.state < 4 else (self.state - 3 if self.state < 10 else self.state - 6)

    def _bit_at(self, probs, i, bit):
        self._bit(probs, i, bit)

    def match_op(self, length, distance):
        pos_state = len(self.data) & 3
        self._bit_at(self.is_match[self.state], pos_state, 1)
        self._bit_at(self.is_rep, self.state, 0)
        self._length(self.len_coders[0], pos_state, length)
        self._distance(distance - 1, length)
        self.reps = [distance - 1] + self.reps[:3]
        self.state = 7 if self.state < 7 else 10
        self._copy(distance - 1, length)

    def rep_op(self, index, length):
        pos_state = len(self.data) & 3
        self._bit_at(self.is_match[self.state], pos_state, 1)
        self._bit_at(self.is_rep, self.state, 1)
        if index == 0:
            self._bit_at(self.g0, self.state, 0)
            self._bit_at(self.rep0_long[self.state], pos_state, 1)
        else:
            self._bit_at(self.g0, self.state, 1)
            if index == 1:
                self._bit_at(self.g1, self.state, 0)
            else:
                self._bit_at(self.g1, self.state, 1)
                self._bit_at(self.g2, self.state, 0 if index == 2 else 1)
            dist = self.reps.pop(index)
            self.reps.insert(0, dist)
        self._length(self.len_coders[1], pos_state, length)
        self.state = 8 if self.state < 7 else 11
        self._copy(self.reps[0], length)

    def short_op(self):
        pos_state = len(self.data) & 3
        self._bit_at(self.is_match[self.state], pos_state, 1)
        self._bit_at(self.is_rep, self.state, 1)
        self._bit_at(self.g0, self.state, 0)
        self._bit_at(self.rep0_long[self.state], pos_state, 0)
        self.state = 9 if self.state < 7 else 11
        self._copy(self.reps[0], 1)

    def run(self, ops):
        for op in ops:
            kind = op[0]
            if kind == 'lit':
                self.literal_op(op[1])
            elif kind == 'match':
                self.match_op(op[1], op[2])
            elif kind == 'rep':
                self.rep_op(op[1], op[2])
            else:
                self.short_op()

    def finish(self, dictionary):
        if self.marker:
            pos_state = len(self.data) & 3
            self._bit_at(self.is_match[self.state], pos_state, 1)
            self._bit_at(self.is_rep, self.state, 0)
            self._length(self.len_coders[0], pos_state, 2)
            self._distance(0xFFFFFFFF, 2)
        for _ in range(5):
            self._shift_low()
        body = bytes(self.out)
        stream = bytearray(struct.pack('<BIII', 0x5D, dictionary, len(self.data), 0)) + body
        stream[9:13] = struct.pack('<I', len(stream))
        return bytes(stream), bytes(self.data)


def encode(ops, dictionary=1 << 16, marker=False):
    e = Encoder(marker)
    e.run(ops)
    return e.finish(dictionary)


def greedy_ops(data, window=4096):
    """Literals and matches from a simple greedy search; matches of 3 bytes or more within the window."""
    ops, i, seen = [], 0, {}
    while i < len(data):
        best = (0, 0)
        key = bytes(data[i:i + 3])
        for j in reversed(seen.get(key, [])[-16:]):
            if i - j > window:
                break
            n = 0
            while i + n < len(data) and n < 273 and data[j + n] == data[i + n]:
                n += 1
            if n > best[0]:
                best = (n, i - j)
        step = 1
        if best[0] >= 3:
            ops.append(('match', best[0], best[1]))
            step = best[0]
        else:
            ops.append(('lit', data[i]))
        for k in range(i, min(i + step, len(data) - 2)):
            seen.setdefault(bytes(data[k:k + 3]), []).append(k)
        i += step
    return ops


def lcg(seed, count):
    out, x = bytearray(), seed
    for _ in range(count):
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF
        out.append((x >> 16) & 0xFF)
    return out


# ---- the standard library as the second opinion ----------------------------------------------------------------------


def stdlib_decode(stream, unknown_size=False):
    """The output of the standard library's decoder, or None for any failure, also a stream that is cut or has bytes left
    over. The header is made fit for the library: bytes 9 to 12 are the upper half of its 64-bit size field."""
    s = bytearray(stream)
    s[9:13] = b'\0\0\0\0'
    if unknown_size:
        s[5:13] = b'\xff' * 8
    d = lzma.LZMADecompressor(format=lzma.FORMAT_ALONE)
    try:
        out = d.decompress(bytes(s))
    except lzma.LZMAError:
        return None
    if not d.eof or d.unused_data:
        return None
    return out


def with_model(image, model):
    out = bytearray(image)
    out[MODEL_AT:MODEL_AT + MODEL_LEN] = model.ljust(MODEL_LEN, b'\0')
    return bytes(out)


# ---- the coverage scripts --------------------------------------------------------------------------------------------


def cover_ops():
    """Every symbol type: literals, a literal after a match, matches of the three length ranges, distances of the short,
    middle and long classes, the short repeat, the four repeat distances."""
    ops = [('lit', b) for b in lcg(7, 130)]
    ops += [('match', 2, 3), ('lit', 77), ('match', 9, 5), ('match', 10, 100), ('match', 17, 33), ('match', 18, 8),
            ('match', 273, 120), ('lit', 5), ('match', 40, 1), ('lit', 9), ('match', 5, 14), ('match', 6, 2),
            ('rep', 0, 4), ('short',), ('rep', 1, 3), ('rep', 2, 12), ('rep', 3, 20), ('rep', 0, 260),
            ('lit', 1), ('short',), ('rep', 1, 2), ('rep', 2, 2), ('rep', 3, 2), ('match', 3, 255), ('short',)]
    ops += [('lit', b) for b in lcg(11, 10)]
    return ops


def far_ops():
    """A long distance (70 000) that needs the direct bits and the align bits, in a stream of about 70 000 bytes."""
    block = bytes(lcg(3, 4))
    ops = [('lit', block[i % 4]) for i in range(70000)]
    ops += [('match', 50, 70000), ('lit', 3), ('match', 273, 69999)]
    return ops


def big_ops(total=4_500_000):
    """About 4.5 MB: a block of 65 536 literals, then matches of 273 bytes at the distance 65 536. The dictionary is
    1 MiB, the image is larger than it."""
    ops = [('lit', b) for b in lcg(5, 65536)]
    done = 65536
    while done + 273 <= total:
        ops.append(('match', 273, 65536))
        done += 273
    return ops


# ---- the output ------------------------------------------------------------------------------------------------------


def flips(stream, image):
    """Streams with one changed byte, and the result of the standard library's decoder for each: an error, or the exact
    bytes. Offsets in the properties byte and in the dictionary size are left out: the pack refuses other properties
    and a dictionary over 1 MiB by its own rule."""
    out = []
    for offset in list(range(5, 13)) + list(range(13, len(stream), 3)):
        for mask in (0x01, 0x80):
            changed = bytearray(stream)
            changed[offset] ^= mask
            result = stdlib_decode(bytes(changed))
            out.append({'offset': offset, 'xor': mask, 'result': 'error' if result is None else result.hex()})
    return out


def build():
    base = open(BASE_IMAGE, 'rb').read()
    files, notes = {}, {}

    def add(name, data, note):
        files[name] = data
        notes[name] = note

    def stream_pair(name, image, ops, note, dictionary=1 << 16, marker=False):
        stream, data = encode(ops, dictionary, marker)
        assert data == image, name
        got = stdlib_decode(stream, unknown_size=marker)
        assert got == image, 'the standard library does not decode %s to its image' % name
        add(name + '.stream', stream, note)
        add(name + '.image', image, 'the image of ' + name + '.stream')

    image_a = with_model(base, UNLISTED_MODEL)
    stream_pair('image_a', image_a, greedy_ops(image_a), 'first-family model, not listed')
    image_listed = with_model(base, LISTED_MODEL)
    stream_pair('image_listed', image_listed, greedy_ops(image_listed), 'listed model of 28 bytes, no zero byte')
    image_listed_2 = with_model(base, LISTED_MODEL_2)
    stream_pair('image_listed_2', image_listed_2, greedy_ops(image_listed_2),
                'second listed model of 28 bytes, no zero byte')
    # the same image with a planted serial number and a planted key, for the tests of the private values
    image_planted = bytearray(image_a)
    image_planted[0x20:0x20 + len(PLANT_SERIAL)] = PLANT_SERIAL
    image_planted[0x80:0x80 + len(PLANT_KEY)] = PLANT_KEY
    stream_pair('image_planted', bytes(image_planted), greedy_ops(bytes(image_planted)),
                'image_a with a planted serial number and a planted key')
    image_table = image_a + b'\0'
    stream_pair('image_table', image_table, greedy_ops(image_table), 'one byte more than the module table gives')
    stream_pair('image_a_marker', image_a, greedy_ops(image_a), 'own encoder, with an end marker', marker=True)
    for name, hexed in STDLIB_FIXED.items():
        stream = bytes.fromhex(hexed)
        assert stdlib_decode(stream, unknown_size=True) == image_a, 'the fixed stream %s does not decode' % name
        add(name + '.stream', stream, 'standard library, with an end marker (fixed input)')

    cover, data = encode(cover_ops())
    stream_pair('cover_ops', data, cover_ops(), 'every symbol type')
    stream_pair('cover_marker', data, cover_ops(), 'every symbol type, with an end marker', marker=True)
    far_data = encode(far_ops(), 1 << 20)[1]
    stream_pair('cover_far', far_data, far_ops(), 'a distance of 70 000', dictionary=1 << 20)
    # an image of 6 000 bytes with a dictionary of 4 096: larger than the dictionary
    small = bytes(lcg(9, 64)) * 94
    ops = [('lit', b) for b in small[:64]] + [('match', 273, 64)] * 21 + [('match', 6000 - 64 - 273 * 21, 64)]
    stream_pair('cover_small_dict', small[:6000], ops, 'an image larger than its dictionary', dictionary=4096)

    # a match distance over the dictionary size of the header: the standard library refuses the stream
    over_ops = [('lit', b) for b in lcg(13, 5100)] + [('match', 100, 5000)]
    over_stream = encode(over_ops, 4096)[0]
    assert stdlib_decode(over_stream) is None, 'the standard library must refuse the stream of a distance over the dictionary'
    add('far_over_dictionary.stream', over_stream,
        'a match distance of 5 000 over the dictionary size of 4 096; the standard library refuses it')

    stream = files['cover_ops.stream']
    add('flips.json', (json.dumps({'stream': 'cover_ops.stream', 'flips': flips(stream, data)}, indent=0) + '\n').encode(),
        'one changed byte per entry, with the result of the standard library')
    return files, notes


def write(out_dir):
    files, notes = build()
    os.makedirs(out_dir, exist_ok=True)
    manifest = []
    for name in sorted(files):
        with open(os.path.join(out_dir, name), 'wb') as f:
            f.write(files[name])
        manifest.append({'file': name, 'sha256': hashlib.sha256(files[name]).hexdigest(), 'description': notes[name]})
    with open(os.path.join(out_dir, 'MANIFEST.json'), 'w') as f:
        f.write('[\n' + ',\n'.join(json.dumps(m) for m in manifest) + '\n]\n')


def write_big(out_dir):
    stream, data = encode(big_ops(), 1 << 20)
    assert stdlib_decode(stream) == data
    os.makedirs(out_dir, exist_ok=True)
    open(os.path.join(out_dir, 'big.stream'), 'wb').write(stream)
    open(os.path.join(out_dir, 'big.image'), 'wb').write(data)


if __name__ == '__main__':
    args = sys.argv[1:]
    if args[:1] == ['--big']:
        write_big(args[1])
    else:
        write(args[0] if args else HERE)
