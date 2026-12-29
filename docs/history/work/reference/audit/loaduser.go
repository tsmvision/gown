package sample

import (
	"encoding/json"
	"fmt"
	"os"
)

type User struct {
	ID   int64  `json:"id"`
	Name string `json:"name"`
}

func LoadUser(path string) (User, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return User{}, fmt.Errorf("read user: %w", err)
	}
	var u User
	if err := json.Unmarshal(data, &u); err != nil {
		return User{}, fmt.Errorf("decode user: %w", err)
	}
	return u, nil
}
