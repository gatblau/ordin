// The Go fixture of the C-33 spike: a program with no problems.
package main

import "fmt"

// Greeting returns the line the program prints.
func Greeting(name string) string {
	return fmt.Sprintf("hello, %s", name)
}

func main() {
	fmt.Println(Greeting("world"))
}
