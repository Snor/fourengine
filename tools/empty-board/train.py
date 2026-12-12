"""Rebuild the first-player column selector from the teacher's search trace."""
import struct
import sys
from pathlib import Path

import numpy as np
from sklearn.tree import DecisionTreeClassifier


def reflected(bits):
    return int.from_bytes(bits.to_bytes(7, "little"), "big")


def training_data(path):
    examples = {}
    with path.open() as trace:
        for line in trace:
            own, occupied, ply, col, work, defender = line.split()
            if int(ply) > 18 or int(defender):
                continue
            own, occupied = int(own, 16), int(occupied, 16)
            col, work = int(col), int(work)
            key = 0x01010101010101 + occupied + own
            if key > reflected(key):
                own, occupied = reflected(own), reflected(occupied)
                col = 6 - col

            # Prefer the most expensive occurrence of a repeated position.
            board = (own, occupied)
            if board not in examples or work > examples[board][1]:
                examples[board] = (col, work)

    own, occupied = np.array(list(examples), dtype=np.uint64).T
    columns, work = np.array(list(examples.values())).T
    planes = np.stack([own, own ^ occupied, occupied], axis=1)
    shifts = np.arange(56, dtype=np.uint64)
    features = ((planes[:, :, None] >> shifts) & 1).reshape(len(own), -1)
    # Keep the original feature layout, including the constant side-to-move bit.
    features = np.stack([*features.astype(np.uint8).T, np.zeros_like(work)], axis=1)
    return features, columns, work


def export_tree(model, destination):
    tree = model.tree_
    with destination.open("wb") as out:
        for i in range(tree.node_count):
            if tree.children_left[i] < 0:
                column = int(model.classes_[np.argmax(tree.value[i, 0])])
                word = 255 | (column << 8)
            else:
                assert 0 <= tree.feature[i] < 168
                assert tree.threshold[i] == 0.5
                assert tree.children_right[i] == tree.children_left[i] + 1
                word = int(tree.feature[i]) | (int(tree.children_left[i]) << 8)
            out.write(struct.pack("<I", word))


if __name__ == "__main__":
    trace, output = map(Path, sys.argv[1:])
    features, columns, work = training_data(trace)
    selector = DecisionTreeClassifier(
        max_leaf_nodes=32001, random_state=3, criterion="entropy"
    )
    selector.fit(features, columns, sample_weight=work ** 0.7)
    export_tree(selector, output)
    print(f"{len(columns)} positions, {selector.get_n_leaves()} leaves")
