package sample

import "slices"

func SortedIDs() []int {
	ids := make([]int, 0, 3)
	ids = append(ids, 7, 2, 5)
	slices.Sort(ids)
	return ids
}
