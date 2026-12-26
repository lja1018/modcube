//! 소리에 주로 쓰는 적응형 Huffman 압축 풀기.
//!
//! StormLib 의 `huff.cpp` (MIT, `LICENSE-StormLib`) 를 Rust 로 옮겼다. 한 글자를 풀 때마다 나무가 바뀌므로 순서까지 같아야 한다.

const END: usize = 0x100;
/// 처음 나오는 글자. 뒤따르는 8비트가 그 글자다
const FRESH: usize = 0x101;

/// 자료 종류마다 글자의 처음 무게. (첫 글자, 무게들)
const WEIGHTS: [&[(usize, &[u32])]; 9] = [
  // Sparse
  &[
    (0, &[10]),
    (255, &[2]),
  ],
  // Binary
  &[
    (0, &[84, 22, 22, 13, 12, 8, 6, 5, 6, 5, 6, 3, 4, 4, 3, 5, 14, 11, 20, 19, 19, 9, 11, 6, 5, 4, 3, 2, 3, 2, 2, 2, 13, 7, 9, 6, 6, 4, 3, 2, 4, 3, 3, 3, 3, 3, 2, 2, 9, 6, 4, 4, 4, 4, 3, 2, 3, 2, 2, 2, 2, 3, 2, 4, 8, 3, 4, 7, 9, 5, 3, 3, 3, 3, 2, 2, 2, 3, 2, 2, 3, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 1, 2, 2, 6, 10, 8, 8, 6, 7, 4, 3, 4, 4, 2, 2, 4, 2, 3, 3, 4, 3, 7, 7, 9, 6, 4, 3, 3, 2, 1, 2, 2, 2, 2, 2, 10, 2, 2, 3, 2, 2, 1, 1, 2, 2, 2, 6, 3, 5, 2, 3, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 2, 4, 4, 4, 7, 9, 8, 12, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 3, 4, 1, 2, 4, 5, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 4, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 3, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 2, 2, 1, 1, 2, 2, 2, 6, 75]),
  ],
  // Text
  &[
    (9, &[3, 39, 0, 0, 35]),
    (32, &[255, 1, 1, 1, 1, 1, 1, 1, 2, 2, 1, 1, 6, 14, 16, 4, 6, 8, 5, 4, 4, 3, 3, 2, 2, 3, 3, 1, 1, 2, 1, 1, 1, 4, 2, 4, 2, 2, 2, 1, 1, 4, 1, 1, 2, 3, 3, 2, 3, 1, 3, 6, 4, 1, 1, 1, 1, 1, 1, 2, 1, 2, 1, 1, 1, 41, 7, 22, 18, 64, 10, 10, 17, 37, 1, 3, 23, 16, 38, 42, 16, 1, 35, 35, 47, 16, 6, 7, 2, 9, 1, 1, 1, 1, 1]),
  ],
  // General
  &[
    (0, &[255, 11, 7, 5, 11, 2, 2, 2, 6, 2, 2, 1, 4, 2, 1, 3, 9, 1, 1, 1, 3, 4, 1, 1, 2, 1, 1, 1, 2, 1, 1, 1, 5, 1, 1, 1, 13, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 3, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 10, 4, 2, 1, 6, 3, 2, 1, 1, 1, 1, 1, 3, 1, 1, 1, 5, 2, 3, 4, 3, 3, 3, 2, 1, 1, 1, 2, 1, 2, 3, 3, 1, 3, 1, 1, 2, 5, 1, 1, 4, 3, 5, 1, 3, 1, 3, 3, 2, 1, 4, 3, 10, 6, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 1, 10, 2, 5, 1, 1, 2, 7, 2, 23, 1, 5, 1, 1, 14, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 6, 2, 1, 4, 5, 1, 1, 2, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 7, 1, 1, 2, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1, 17]),
  ],
  // ADPCM_4
  &[
    (0, &[255, 251, 152, 154, 132, 133, 99, 100, 62, 62, 34, 34, 19, 19, 24, 23]),
  ],
  // ADPCM_6
  &[
    (0, &[255, 241, 157, 158, 154, 155, 154, 151, 147, 147, 140, 142, 134, 136, 128, 130, 124, 124, 114, 115, 105, 107, 95, 96, 85, 86, 74, 75, 64, 65, 55, 55, 47, 47, 39, 39, 33, 33, 27, 28, 23, 23, 19, 19, 16, 16, 13, 13, 11, 11, 9, 9, 8, 8, 7, 7, 6, 5, 5, 4, 4, 4, 25, 24]),
  ],
  // Stereo_3
  &[
    (0, &[195, 203, 245, 65, 255, 123, 247, 33]),
    (64, &[191, 204, 242, 64, 253, 124, 247, 34]),
    (128, &[122, 70]),
  ],
  // Stereo_4
  &[
    (0, &[195, 217, 239, 61, 249, 124, 233, 30, 253, 171, 241, 44, 252, 91, 254, 23]),
    (64, &[189, 217, 236, 61, 245, 125, 232, 29, 251, 174, 240, 44, 251, 92, 255, 24]),
    (128, &[112, 108]),
  ],
  // Stereo_5
  &[
    (0, &[186, 197, 218, 51, 227, 109, 216, 24, 229, 148, 218, 35, 223, 74, 209, 16, 238, 175, 228, 44, 234, 90, 222, 21, 244, 135, 233, 33, 246, 67, 252, 18]),
    (64, &[176, 199, 216, 51, 227, 107, 214, 24, 231, 149, 216, 35, 219, 73, 208, 17, 233, 178, 226, 43, 232, 92, 221, 21, 241, 135, 231, 32, 247, 68, 255, 19]),
    (128, &[95, 158]),
  ],
];

/// 목록의 머리. 머리 다음이 가장 무겁고, 머리 앞이 가장 가볍다
const HEAD: usize = 0;
const NONE: usize = usize::MAX;
const MAX_NODES: usize = 516;

#[derive(Clone, Copy)]
struct Node {
  next: usize,
  prev: usize,
  value: usize,
  weight: u32,
  parent: usize,
  /// 가벼운 쪽 자식. 무거운 쪽은 목록에서 그 앞이다
  child: usize,
}

struct Tree {
  nodes: Vec<Node>,
  by_value: [usize; 0x102],
}

impl Tree {
  fn new(kind: usize) -> Option<Self> {
    let head = Node { next: HEAD, prev: HEAD, value: 0, weight: 0, parent: NONE, child: NONE };
    let mut t = Tree { nodes: Vec::with_capacity(MAX_NODES), by_value: [NONE; 0x102] };
    t.nodes.push(head);
    let mut max = 0;
    for (start, weights) in *WEIGHTS.get(kind & 0x0f)? {
      for (i, w) in weights.iter().enumerate().filter(|(_, w)| **w != 0) {
        let n = t.add(HEAD, start + i, *w)?;
        t.by_value[start + i] = n;
        t.settle(n, &mut max);
      }
    }
    for v in [END, FRESH] {
      t.by_value[v] = t.add(t.nodes[HEAD].prev, v, 1)?;
    }
    let mut low = t.nodes[HEAD].prev;
    while low != HEAD {
      let high = t.nodes[low].prev;
      if high == HEAD {
        break;
      }
      let n = t.add(HEAD, 0, t.nodes[high].weight + t.nodes[low].weight)?;
      t.nodes[low].parent = n;
      t.nodes[high].parent = n;
      t.nodes[n].child = low;
      t.settle(n, &mut max);
      low = t.nodes[high].prev;
    }
    Some(t)
  }

  /// `after` 바로 뒤에 넣는다
  fn link(&mut self, after: usize, n: usize) {
    let next = self.nodes[after].next;
    self.nodes[n].next = next;
    self.nodes[n].prev = after;
    self.nodes[next].prev = n;
    self.nodes[after].next = n;
  }

  fn unlink(&mut self, n: usize) {
    let Node { next, prev, .. } = self.nodes[n];
    self.nodes[prev].next = next;
    self.nodes[next].prev = prev;
  }

  fn add(&mut self, after: usize, value: usize, weight: u32) -> Option<usize> {
    let n = self.nodes.len();
    if n >= MAX_NODES {
      return None;
    }
    self.nodes.push(Node { next: HEAD, prev: HEAD, value, weight, parent: NONE, child: NONE });
    self.link(after, n);
    Some(n)
  }

  /// `from` 부터 무거운 쪽으로 가며 `weight` 이상인 첫 마디. 없으면 머리
  fn heavier(&self, mut from: usize, weight: u32) -> usize {
    while from != HEAD && self.nodes[from].weight < weight {
      from = self.nodes[from].prev;
    }
    from
  }

  /// 맨 앞에 넣은 마디를 무게에 맞는 자리로
  fn settle(&mut self, n: usize, max: &mut u32) {
    let weight = self.nodes[n].weight;
    if weight < *max {
      let after = self.heavier(self.nodes[HEAD].prev, weight);
      self.unlink(n);
      self.link(after, n);
    } else {
      *max = weight;
    }
  }

  /// 무게를 1 늘리고, 뿌리까지 올라가며 순서를 맞춘다
  fn grow(&mut self, mut n: usize) -> Option<()> {
    while n != NONE {
      self.nodes[n].weight += 1;
      let above = self.heavier(self.nodes[n].prev, self.nodes[n].weight);
      let other = self.nodes[above].next;
      if other != n {
        self.unlink(other);
        self.link(n, other);
        self.unlink(n);
        self.link(above, n);
        let (mine, theirs) = (self.nodes[n].parent, self.nodes[other].parent);
        if mine == NONE || theirs == NONE {
          return None;
        }
        let low = self.nodes[theirs].child;
        if self.nodes[mine].child == n {
          self.nodes[mine].child = other;
        }
        if low == other {
          self.nodes[theirs].child = n;
        }
        self.nodes[n].parent = theirs;
        self.nodes[other].parent = mine;
      }
      n = self.nodes[n].parent;
    }
    Some(())
  }

  /// 가장 가벼운 마디를 둘로 나눠 새 글자를 넣는다
  fn split(&mut self, value: usize) -> Option<()> {
    let last = self.nodes[HEAD].prev;
    let Node { value: old, weight, .. } = self.nodes[last];
    let high = self.add(last, old, weight)?;
    self.nodes[high].parent = last;
    self.by_value[old] = high;
    let low = self.add(high, value, 0)?;
    self.nodes[low].parent = last;
    self.nodes[last].child = low;
    self.by_value[value] = low;
    self.grow(low)
  }
}

struct Bits<'a> {
  data: &'a [u8],
  at: usize,
}

impl Bits<'_> {
  fn one(&mut self) -> Option<usize> {
    let bit = self.data.get(self.at / 8)? >> (self.at % 8) & 1;
    self.at += 1;
    Some(usize::from(bit))
  }

  fn byte(&mut self) -> Option<usize> {
    (0..8).try_fold(0, |v, i| Some(v | self.one()? << i))
  }
}

/// `limit` 보다 많이 풀리거나 형식이 다르면 None
pub(super) fn unhuff(data: &[u8], limit: usize) -> Option<Vec<u8>> {
  let mut bits = Bits { data, at: 0 };
  let kind = bits.byte()?;
  let mut tree = Tree::new(kind)?;
  let mut out = Vec::new();
  loop {
    let mut n = tree.nodes[HEAD].next;
    while tree.nodes[n].child != NONE {
      let low = tree.nodes[n].child;
      n = if bits.one()? == 1 { tree.nodes[low].prev } else { low };
    }
    let mut value = tree.nodes[n].value;
    if value == END {
      return Some(out);
    }
    if value == FRESH {
      value = bits.byte()?;
      tree.split(value)?;
      if kind != 0 {
        tree.grow(tree.by_value[value])?;
      }
    }
    if out.len() == limit {
      return None;
    }
    out.push(value as u8);
    if kind == 0 {
      tree.grow(tree.by_value[value])?;
    }
  }
}
