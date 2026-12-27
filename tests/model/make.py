"""Makes a tiny stand-in for the NLLB model, to test the Rust decoding loop.

It has the same inputs and outputs as the real files, but simply copies the
English tokens. It answers wrongly if the loop mixes up the cache, the cache
flag, padding or the last position, so a passing test means those are right.

    pip install onnx "tokenizers<1" onnxruntime
    python tests/model/make.py /tmp/tiny
    NP_TEST_MODEL=/tmp/tiny ORT_DYLIB_PATH=<libonnxruntime.so> \
      cargo test -p notplayer-core --features offline -- --ignored decoding
"""
import pathlib, sys
from onnx import TensorProto as T, helper as h, save, checker
from tokenizers import Tokenizer, models, pre_tokenizers, decoders

out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
words = '<s> <pad> </s> <unk> eng_Latn ckb_Arab hello world one two three four five six yes no .'.split()
V, LAYERS, HEADS, DIM = len(words), 2, 2, 3
tok = Tokenizer(models.WordLevel({w: i for i, w in enumerate(words)}, unk_token='<unk>'))
tok.pre_tokenizer = pre_tokenizers.WhitespaceSplit()
tok.add_special_tokens(words[:6])
tok.save(str(out / 'tokenizer.json'))

def const(name, vals, ty=T.INT64, dims=None): return h.make_tensor(name, ty, dims if dims is not None else [len(vals)], vals)
vi = h.make_tensor_value_info
def model(g, f):
    m = h.make_model(g, opset_imports=[h.make_opsetid('', 17)], ir_version=8); checker.check_model(m); save(m, str(out / f))

model(h.make_graph([
    h.make_node('Cast', ['input_ids'], ['f'], to=T.FLOAT),
    h.make_node('Unsqueeze', ['f', 'ax2'], ['u']),
    h.make_node('Tile', ['u', 'rep'], ['last_hidden_state']),
    h.make_node('Identity', ['attention_mask'], ['unused']),
], 'enc', [vi('input_ids', T.INT64, ['b', 's']), vi('attention_mask', T.INT64, ['b', 's'])],
    [vi('last_hidden_state', T.FLOAT, ['b', 's', 4])], [const('ax2', [2]), const('rep', [1, 1, 4])]), 'encoder_model_quantized.onnx')

inputs = [vi('encoder_attention_mask', T.INT64, ['b', 's']), vi('input_ids', T.INT64, ['b', 't']), vi('encoder_hidden_states', T.FLOAT, ['b', 's', 4])]
outputs = [vi('logits', T.FLOAT, ['b', 't', V])]
pasts = [f'{i}.{w}.{k}' for i in range(LAYERS) for w in ('decoder', 'encoder') for k in ('key', 'value')]
inputs += [vi(f'past_key_values.{p}', T.FLOAT, ['b', HEADS, 'x', DIM]) for p in pasts] + [vi('use_cache_branch', T.BOOL, [1])]
outputs += [vi(f'present.{p}', T.FLOAT, ['pb', HEADS, 'px', DIM]) for p in pasts]
E = lambda n: vi(n, T.FLOAT, ['eb', HEADS, 'es', DIM])
nodes = [
    # Tokens seen so far. The dummy cache of the first step must not count.
    h.make_node('Shape', ['past_key_values.0.decoder.key'], ['pshape']),
    h.make_node('Gather', ['pshape', 'two'], ['plen']),
    h.make_node('Cast', ['use_cache_branch'], ['flag'], to=T.INT64),
    h.make_node('Mul', ['plen', 'flag'], ['plen2']),
    h.make_node('Shape', ['input_ids'], ['ishape']),
    h.make_node('Gather', ['ishape', 'zero'], ['b']), h.make_node('Gather', ['ishape', 'one'], ['t']),
    h.make_node('Add', ['plen2', 't'], ['len']),
    h.make_node('Concat', ['b', 'heads', 'len', 'dim'], ['dshape'], axis=0),
    h.make_node('ConstantOfShape', ['dshape'], ['dkv']),
    # The English tokens come from the encoder first, then only from the cache.
    h.make_node('Transpose', ['encoder_hidden_states'], ['ht'], perm=[0, 2, 1]),
    h.make_node('Unsqueeze', ['ht', 'one'], ['h1']), h.make_node('Tile', ['h1', 'rep4'], ['h2']),
    h.make_node('Transpose', ['h2'], ['h3'], perm=[0, 1, 3, 2]),
    h.make_node('Slice', ['h3', 'zero', 'dim', 'three'], ['fresh']),
    h.make_node('If', ['use_cache_branch'], ['ekv', 'ekv_out'],
        then_branch=h.make_graph([h.make_node('Identity', ['past_key_values.0.encoder.key'], ['a']), h.make_node('Constant', [], ['z'], value=const('zz', [0.0] * 6, T.FLOAT, [1, 2, 1, 3]))], 'cached', [], [E('a'), E('z')]),
        else_branch=h.make_graph([h.make_node('Identity', ['fresh'], ['c']), h.make_node('Identity', ['fresh'], ['d'])], 'first', [], [E('c'), E('d')])),
    h.make_node('Slice', ['ekv', 'z2', 'o2', 'a2'], ['e1']), h.make_node('Squeeze', ['e1', 'a2'], ['src']),
    h.make_node('Shape', ['src'], ['sshape']), h.make_node('Gather', ['sshape', 'one'], ['slen']),
    h.make_node('Sub', ['len', 'one'], ['pos']), h.make_node('Sub', ['slen', 'one'], ['last']), h.make_node('Min', ['pos', 'last'], ['at']),
    h.make_node('Gather', ['src', 'at'], ['tokf'], axis=1), h.make_node('Cast', ['tokf'], ['tok'], to=T.INT64),
    h.make_node('OneHot', ['tok', 'depth', 'offon'], ['hot'], axis=-1),
    h.make_node('Sub', ['t', 'one'], ['tm1']), h.make_node('Concat', ['b', 'tm1', 'depth'], ['zshape'], axis=0),
    h.make_node('ConstantOfShape', ['zshape'], ['zeros']), h.make_node('Concat', ['zeros', 'hot'], ['logits'], axis=1),
]
nodes += [h.make_node('Identity', ['dkv' if 'decoder' in p else 'ekv_out'], [f'present.{p}']) for p in pasts]
model(h.make_graph(nodes, 'dec', inputs, outputs, [
    const('zero', [0]), const('one', [1]), const('two', [2]), const('three', [3]), const('heads', [HEADS]), const('dim', [DIM]), const('depth', [V]),
    const('rep4', [1, HEADS, 1, 1]), const('offon', [0.0, 5.0], T.FLOAT), const('z2', [0, 0]), const('o2', [1, 1]), const('a2', [1, 3])]), 'decoder_model_merged_quantized.onnx')
(out / 'ready').write_text('1')
