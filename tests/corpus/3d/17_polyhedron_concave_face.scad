// A pentagonal prism with a V notch in its top face (concave polygon face)
points = [
    [0,0,0], [10,0,0], [10,10,0], [5,4,0], [0,10,0],
    [0,0,5], [10,0,5], [10,10,5], [5,4,5], [0,10,5]
];
faces = [
    [0,4,3,2,1],
    [5,6,7,8,9],
    [0,1,6,5],
    [1,2,7,6],
    [2,3,8,7],
    [3,4,9,8],
    [4,0,5,9]
];
polyhedron(points, faces);
