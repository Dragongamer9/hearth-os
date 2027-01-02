// A program made with Go that checks itself: what Go needs of Windows is another list than what C does (threads that are stopped, stacks of its own, the clock in
// the page at 0x7ffe0000, files and the network by way of a port that says what's done).
package main

import (
	"bufio"
	"context"
	"crypto/sha256"
	"errors"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

var wrong int

func check(ok bool, what string, more ...any) {
	if !ok {
		wrong++
		fmt.Println("WRONG:", what, fmt.Sprint(more...))
	}
}

type tree struct{ a, b *tree }

func grow(n int) *tree {
	if n == 0 {
		return &tree{}
	}
	return &tree{grow(n - 1), grow(n - 1)}
}
func (t *tree) count() int {
	if t.a == nil {
		return 1
	}
	return 1 + t.a.count() + t.b.count()
}

var nowhere *tree

// The processor stops it, Go makes a panic of that, and we take it. Deep down a small stack of Go's own.
func falls(n int) (said string) {
	var room [64]byte
	room[n%64] = 1
	if n > 0 {
		return falls(n-1) + string(room[:0])
	}
	defer func() { said = fmt.Sprint(recover()) }()
	return fmt.Sprint(nowhere.a)
}
func by(a, b int) (said string) {
	defer func() { said = fmt.Sprint(recover()) }()
	return fmt.Sprint(a / b)
}

func memory() {
	// some that never stop by themselves, while memory is cleaned up over and over: each has to be stopped in the middle
	var over atomic.Bool
	var all sync.WaitGroup
	n := runtime.GOMAXPROCS(0) + 2
	sums := make([]int, n*16)
	for i := 0; i < n; i++ {
		i := i
		all.Add(1)
		go func() {
			defer all.Done()
			s := 0
			for k := 0; k < 300_000_000; k++ {
				s += k & 3
			}
			sums[i*16] = s
		}()
	}
	for i := 0; i < 4; i++ {
		all.Add(1)
		go func() {
			defer all.Done()
			for !over.Load() {
				if c := grow(12).count(); c != 8191 {
					check(false, "a tree", c)
				}
			}
		}()
	}
	begin := time.Now()
	rounds := 0
	for ; rounds < 50 && time.Since(begin) < 20*time.Second; rounds++ {
		runtime.GC()
	}
	over.Store(true)
	all.Wait()
	check(rounds == 50, "cleaning up is too slow", rounds)
	for i := 0; i < n; i++ {
		check(sums[i*16] == 450_000_000, "a number of a stopped one", sums[i*16])
	}
	fmt.Printf("%d rounds of cleaning up in %v\n", rounds, time.Since(begin).Round(time.Millisecond))
}

func clock() {
	a, w := time.Now(), time.Now().UnixNano()
	time.Sleep(30 * time.Millisecond)
	d := time.Since(a)
	check(d > 28*time.Millisecond && d < 400*time.Millisecond, "sleeping", d)
	last := time.Now()
	for i := 0; i < 2_000_000; i++ {
		t := time.Now()
		if t.Before(last) {
			check(false, "time goes back", last.Sub(t))
			break
		}
		last = t
	}
	check(last.UnixNano() > w, "the clock")
	t := time.NewTicker(5 * time.Millisecond)
	for i := 0; i < 10; i++ {
		<-t.C
	}
	c, stop := context.WithTimeout(context.Background(), 20*time.Millisecond)
	defer stop()
	<-c.Done()
	check(errors.Is(c.Err(), context.DeadlineExceeded), "a deadline")
}

func files() {
	d, e := os.MkdirTemp("", "go é")
	check(e == nil, "a folder", e)
	defer func() { check(os.RemoveAll(d) == nil, "taking it away") }()
	p := filepath.Join(d, "a.txt")
	check(os.WriteFile(p, []byte("one\ntwo\n"), 0o644) == nil, "writing")
	f, e := os.OpenFile(p, os.O_APPEND|os.O_WRONLY, 0)
	check(e == nil, "adding", e)
	fmt.Fprintln(f, "three")
	check(f.Sync() == nil && f.Close() == nil, "closing")
	b, e := os.ReadFile(p)
	check(string(b) == "one\ntwo\nthree\n", "reading", string(b), e)
	check(os.Rename(p, filepath.Join(d, "b.txt")) == nil, "renaming")
	_, e = os.Stat(p)
	check(os.IsNotExist(e), "it's gone", e)
	check(os.MkdirAll(filepath.Join(d, "x", "y", "z"), 0o755) == nil, "folders")
	for i := 0; i < 300; i++ {
		os.WriteFile(filepath.Join(d, "x", fmt.Sprint(i)), []byte{1}, 0o644)
	}
	n := 0
	filepath.WalkDir(d, func(p string, e os.DirEntry, err error) error { n++; return err })
	check(n == 305, "walking", n)
	s, e := os.Stat(filepath.Join(d, "b.txt"))
	check(e == nil && s.Size() == 14 && time.Since(s.ModTime()) < time.Minute && !s.IsDir(), "looking at it", e)
	when := time.Date(2020, 1, 2, 3, 4, 5, 0, time.UTC)
	check(os.Chtimes(filepath.Join(d, "b.txt"), when, when) == nil, "its time")
	s, e = os.Stat(filepath.Join(d, "b.txt"))
	check(e == nil && s.ModTime().Equal(when), "its time again", e)
	r, e := filepath.EvalSymlinks(d)
	check(e == nil && r != "", "its real place", e)
	_, e = os.Open(filepath.Join(d, "none"))
	check(errors.Is(e, os.ErrNotExist), "one that isn't there", e)
}

func others() {
	me, e := os.Executable()
	check(e == nil, "who we are", e)
	c := exec.Command(me, "child", "a b", `say "hi"`)
	c.Env = append(os.Environ(), "MINE=yes é")
	c.Stdin = strings.NewReader(strings.Repeat("line\n", 50000))
	out, e := c.Output()
	check(e == nil && string(out) == "a b|say \"hi\"|yes é|50000\n", "another one", string(out), e)
	e = exec.Command(me, "ends", "7").Run()
	var x *exec.ExitError
	check(errors.As(e, &x) && x.ExitCode() == 7, "what it ended with", e)
	t, stop := context.WithTimeout(context.Background(), 300*time.Millisecond)
	defer stop()
	begin := time.Now()
	check(exec.CommandContext(t, me, "waits").Run() != nil && time.Since(begin) < 5*time.Second, "one that's ended")
	_, e = exec.LookPath("no-such-program")
	check(e != nil, "one that isn't there")
	o, e := exec.Command("cmd", "/c", "echo", "hello").Output()
	check(strings.TrimSpace(string(o)) == "hello", "the command prompt", string(o), e)
}

func network() {
	l, e := net.Listen("tcp", "127.0.0.1:0")
	check(e == nil, "listening", e)
	if e != nil {
		return
	}
	s := &http.Server{Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		b, _ := io.ReadAll(r.Body)
		fmt.Fprintf(w, "%s %s %x", r.Method, r.URL.Path, sha256.Sum256(b))
	})}
	go s.Serve(l)
	big := strings.Repeat("0123456789", 100_000)
	want := fmt.Sprintf("POST /x %x", sha256.Sum256([]byte(big)))
	var all sync.WaitGroup
	for i := 0; i < 20; i++ {
		all.Add(1)
		go func() {
			defer all.Done()
			for k := 0; k < 5; k++ {
				r, e := http.Post("http://"+l.Addr().String()+"/x", "text/plain", strings.NewReader(big))
				if e != nil {
					check(false, "asking", e)
					return
				}
				b, e := io.ReadAll(r.Body)
				r.Body.Close()
				check(string(b) == want, "the answer", len(b), e)
			}
		}()
	}
	all.Wait()
	check(s.Shutdown(context.Background()) == nil, "stopping it")
	_, e = net.DialTimeout("tcp", l.Addr().String(), time.Second)
	check(e != nil, "nobody's there")
	a, e := net.ListenPacket("udp", "127.0.0.1:0")
	check(e == nil, "udp", e)
	if e == nil {
		b, e := net.Dial("udp", a.LocalAddr().String())
		check(e == nil, "udp out", e)
		if e == nil {
			b.Write([]byte("ping"))
		}
		p := make([]byte, 99)
		a.SetReadDeadline(time.Now().Add(3 * time.Second))
		n, _, e := a.ReadFrom(p)
		check(string(p[:n]) == "ping", "udp says", e)
		a.SetReadDeadline(time.Now().Add(20 * time.Millisecond))
		_, _, e = a.ReadFrom(p)
		check(errors.Is(e, os.ErrDeadlineExceeded), "udp waits", e)
	}
	h, e := net.LookupHost("localhost")
	check(e == nil && len(h) > 0, "names", h, e)
}

func main() {
	if len(os.Args) > 1 {
		switch os.Args[1] {
		case "child":
			n := 0
			for s := bufio.NewScanner(os.Stdin); s.Scan(); n++ {
			}
			fmt.Printf("%s|%s|%s|%d\n", os.Args[2], os.Args[3], os.Getenv("MINE"), n)
			return
		case "ends":
			os.Exit(7)
		case "waits":
			time.Sleep(time.Minute)
		case "panics":
			panic("as it should")
		case "quick":
			fmt.Println("quick")
			return
		}
	}
	signal.Notify(make(chan os.Signal, 1), os.Interrupt)
	for _, p := range []struct {
		name string
		do   func()
	}{{"clock", clock}, {"falls", func() {
		for _, n := range []int{0, 3, 20, 1000} {
			s := ""
			done := make(chan bool)
			go func() { s = falls(n); done <- true }()
			<-done
			check(strings.Contains(s, "nil pointer"), "an address that isn't there", s)
		}
		check(strings.Contains(by(1, len(os.Args)-len(os.Args)), "divide by zero"), "dividing by nothing")
	}}, {"memory", memory}, {"files", files}, {"others", others}, {"network", network}} {
		fmt.Println("-", p.name)
		p.do()
	}
	if wrong > 0 {
		fmt.Println(wrong, "WRONG")
		os.Exit(1)
	}
	fmt.Println("ALL RIGHT with", runtime.Version(), runtime.GOARCH)
}
