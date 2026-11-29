/* The n-body simulation of the Computer Language Benchmarks Game: five
   bodies of the solar system, `n` steps of 0.01 days. The same algorithm
   as `nbody.t`, line for line. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#define PI 3.141592653589793
#define SOLAR_MASS (4.0 * PI * PI)
#define DAYS_PER_YEAR 365.24

typedef struct { double x, y, z, vx, vy, vz, mass; } Body;

static Body body(double x, double y, double z, double vx, double vy, double vz, double mass) {
    return (Body){x, y, z, vx * DAYS_PER_YEAR, vy * DAYS_PER_YEAR, vz * DAYS_PER_YEAR,
                  mass * SOLAR_MASS};
}

static void bodies(Body b[5]) {
    b[0] = body(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    b[1] = body(4.84143144246472090e+00, -1.16032004402742839e+00, -1.03622044471123109e-01,
                1.66007664274403694e-03, 7.69901118419740425e-03, -6.90460016972063023e-05,
                9.54791938424326609e-04);
    b[2] = body(8.34336671824457987e+00, 4.12479856412430479e+00, -4.03523417114321381e-01,
                -2.76742510726862411e-03, 4.99852801234917238e-03, 2.30417297573763929e-05,
                2.85885980666130812e-04);
    b[3] = body(1.28943695621391310e+01, -1.51111514016986312e+01, -2.23307578892655734e-01,
                2.96460137564761618e-03, 2.37847173959480950e-03, -2.96589568540237556e-05,
                4.36624404335156298e-05);
    b[4] = body(1.53796971148509165e+01, -2.59193146099879641e+01, 1.79258772950371181e-01,
                2.68067772490389322e-03, 1.62824170038242295e-03, -9.51592254519715870e-05,
                5.15138902046611451e-05);
}

static void offset_momentum(Body b[5]) {
    double px = 0.0, py = 0.0, pz = 0.0;
    for (int i = 0; i < 5; i++) {
        px = px + b[i].vx * b[i].mass;
        py = py + b[i].vy * b[i].mass;
        pz = pz + b[i].vz * b[i].mass;
    }
    b[0].vx = -px / SOLAR_MASS;
    b[0].vy = -py / SOLAR_MASS;
    b[0].vz = -pz / SOLAR_MASS;
}

static double energy(const Body b[5]) {
    double e = 0.0;
    for (int i = 0; i < 5; i++) {
        Body bi = b[i];
        e = e + 0.5 * bi.mass * (bi.vx * bi.vx + bi.vy * bi.vy + bi.vz * bi.vz);
        for (int j = i + 1; j < 5; j++) {
            Body bj = b[j];
            double dx = bi.x - bj.x, dy = bi.y - bj.y, dz = bi.z - bj.z;
            e = e - bi.mass * bj.mass / sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    return e;
}

static void advance(Body b[5], double dt) {
    for (int i = 0; i < 5; i++) {
        for (int j = i + 1; j < 5; j++) {
            double dx = b[i].x - b[j].x;
            double dy = b[i].y - b[j].y;
            double dz = b[i].z - b[j].z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * sqrt(d2));
            double mi = b[i].mass * mag;
            double mj = b[j].mass * mag;
            b[i].vx = b[i].vx - dx * mj;
            b[i].vy = b[i].vy - dy * mj;
            b[i].vz = b[i].vz - dz * mj;
            b[j].vx = b[j].vx + dx * mi;
            b[j].vy = b[j].vy + dy * mi;
            b[j].vz = b[j].vz + dz * mi;
        }
    }
    for (int i = 0; i < 5; i++) {
        b[i].x = b[i].x + dt * b[i].vx;
        b[i].y = b[i].y + dt * b[i].vy;
        b[i].z = b[i].z + dt * b[i].vz;
    }
}

int main(int argc, char **argv) {
    long n = argc > 1 ? atol(argv[1]) : 1000;
    Body b[5];
    bodies(b);
    offset_momentum(b);
    printf("%.9f\n", energy(b));
    for (long i = 0; i < n; i++) advance(b, 0.01);
    printf("%.9f\n", energy(b));
    return 0;
}
